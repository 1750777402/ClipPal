// 发布版打包入口。使用同一套 Cargo Tauri 配置，自动生成更新清单。
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, rmSync, statSync, writeFileSync } from 'node:fs';
import { homedir, tmpdir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { Writable } from 'node:stream';
import { fileURLToPath } from 'node:url';
import JSON5 from '../frontend/node_modules/json5/lib/index.js';

const repo = fileURLToPath(new URL('../', import.meta.url));
const configPath = join(repo, 'src-tauri', 'app.config.json5');
const readJson = path => JSON.parse(readFileSync(path, 'utf8'));

function cargo(args, options = {}) {
  const result = spawnSync('cargo', args, { cwd: repo, stdio: 'inherit', ...options });
  if (result.error) throw result.error;
  if (result.status !== 0) throw new Error('Cargo 命令执行失败，请查看上方输出。');
  return result.stdout;
}

// readline 保留终端编辑能力，丢弃回显输出，密码只在当前进程中读取。
async function promptSigningPassword() {
  const prompt = createInterface({
    input: process.stdin,
    output: new Writable({ write(_chunk, _encoding, done) { done(); } }),
    terminal: true,
    historySize: 0,
  });
  process.stderr.write('请输入生成更新密钥时设置的密码：');
  try {
    return await new Promise((resolve, reject) => {
      prompt.once('close', () => reject(new Error('已取消签名。')));
      prompt.once('SIGINT', () => prompt.close());
      prompt.question('', resolve);
    });
  } finally {
    prompt.close();
    process.stderr.write('\n');
  }
}

// 用 Tauri 给临时文件试签，确保密码通过校验后才开始编译。
async function validatedSigningPassword(keyPath) {
  const directory = mkdtempSync(join(tmpdir(), 'clippal-sign-'));
  const probe = join(directory, 'probe.txt');
  const env = { ...process.env, TAURI_PRIVATE_KEY_PATH: keyPath };
  delete env.TAURI_PRIVATE_KEY;
  function canSign(password) {
    const result = spawnSync('cargo', ['tauri', 'signer', 'sign', probe], {
      cwd: repo,
      encoding: 'utf8',
      env: { ...env, TAURI_PRIVATE_KEY_PASSWORD: password },
      stdio: ['ignore', 'pipe', 'pipe'],
    });
    if (result.error) throw result.error;
    if (result.status === 0) return true;
    if (/wrong password for that key/i.test(result.stderr)) return false;
    throw new Error('无法试签更新文件，请检查 Cargo Tauri 和 key_path 指向的签名私钥。');
  }

  try {
    writeFileSync(probe, 'ClipPal updater signing probe\n');
    const password = process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? '';
    if (canSign(password)) return password;
    if (process.stdin.isTTY && process.stderr.isTTY) {
      const enteredPassword = await promptSigningPassword();
      if (canSign(enteredPassword)) return enteredPassword;
    }
    throw new Error('更新签名密码与 key_path 指向的私钥不匹配。请核对私钥和生成时设置的密码后重试。');
  } finally {
    rmSync(directory, { recursive: true, force: true });
  }
}

// 只收集本轮打包实际生成的文件，避免误把旧版安装文件或签名加入清单。
function freshFiles(directory, started, suffix) {
  if (!existsSync(directory)) return [];
  return readdirSync(directory)
    .map(name => join(directory, name))
    .filter(path => path.endsWith(suffix) && statSync(path).isFile() && statSync(path).mtimeMs >= started);
}

function requireFile(files, description) {
  if (files.length !== 1) throw new Error(`本次打包应生成一个${description}，实际找到 ${files.length} 个。`);
  return files[0];
}

async function release(edition) {
  if (!['local', 'self-hosted'].includes(edition)) {
    throw new Error('用法：node scripts/release-desktop.mjs local 或 self-hosted');
  }
  if (!existsSync(configPath)) throw new Error('请先准备 src-tauri/app.config.json5。');

  const channel = JSON5.parse(readFileSync(configPath, 'utf8')).release?.[edition];
  if (!channel) throw new Error('请参考 app.config.example.json5 填写 app.config.json5 中对应版本的 release 配置。');
  const baseUrl = new URL(channel.base_url);
  if (baseUrl.protocol !== 'https:' || baseUrl.search || baseUrl.hash || baseUrl.username || baseUrl.password || baseUrl.hostname === 'updates.example.com') {
    throw new Error('请填写实际的 HTTPS 发布目录地址。');
  }
  const base = baseUrl.href.replace(/\/+$/, '');
  // 私钥只在构建进程中使用。公钥从同名 .pub 文件读取并嵌入客户端。
  const keyPath = resolve(repo, (channel.key_path ?? '~/clippal-update.key').replace(/^~(?=[/\\])/, homedir()));
  if (!existsSync(keyPath) || !existsSync(keyPath + '.pub')) {
    throw new Error('未找到签名密钥及对应的 .pub 公钥，请先生成或复制密钥。');
  }

  const version = readJson(join(repo, 'src-tauri', 'tauri.conf.json')).version;
  const frontendVersion = readJson(join(repo, 'frontend', 'package.json')).version;
  const metadata = JSON.parse(cargo(['metadata', '--no-deps', '--locked', '--format-version', '1'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] }));
  const appVersion = metadata.packages.find(pkg => pkg.name === 'ClipPal')?.version;
  if (!/^\d+\.\d+\.\d+$/.test(version) || version !== appVersion || version !== frontendVersion) {
    throw new Error('请先统一桌面应用、Cargo 和前端的版本号，并更新锁文件。');
  }

  // 使用实际 Rust 工具链的原生架构，兼容直接安装 Rust 和 rustup 安装。
  const rust = spawnSync('rustc', ['-vV'], { cwd: repo, encoding: 'utf8' });
  if (rust.error) throw rust.error;
  if (rust.status !== 0) throw new Error('无法读取 Rust 工具链，请检查 rustc。');
  const host = rust.stdout.match(/^host: (aarch64|x86_64)-(apple-darwin|pc-windows-msvc)$/m);
  if (!host) throw new Error('请选择 macOS 或 Windows MSVC 的 64 位 Rust 工具链。');
  const arch = host[1];
  const os = host[2] === 'apple-darwin' ? 'darwin' : 'windows';
  const platform = `${os}-${arch}`;
  // Gitee 的发行版地址为 releases/download/标签/附件名，不能嵌套目录。
  const giteeRelease = baseUrl.hostname === 'gitee.com' && /\/releases\/download\/?$/.test(baseUrl.pathname);
  const manifestName = giteeRelease ? `latest-${edition}-${platform}.json` : 'latest.json';
  const manifestUrl = giteeRelease ? `${base}/latest/${manifestName}` : `${base}/${platform}/${manifestName}`;
  const artifactUrl = giteeRelease ? `${base}/v${version}-Release` : `${base}/${platform}/${version}`;
  // 同一发行版可能包含多个版本类型和架构，附件名必须唯一。
  const artifactName = path => giteeRelease ? `${edition}-${platform}-${basename(path)}` : basename(path);
  const output = join(metadata.target_directory, 'release-packages', edition, platform, version);
  const bundle = join(metadata.target_directory, 'release', 'bundle');
  const releaseConfig = {
    bundle: { createUpdaterArtifacts: true },
    plugins: { updater: {
      pubkey: readFileSync(keyPath + '.pub', 'utf8').trim(),
      endpoints: [manifestUrl],
    } },
  };
  const password = await validatedSigningPassword(keyPath);
  console.log(`正在构建 ClipPal ${version} / ${edition} / ${platform}`);
  // 原生打包无需显式 --target，避免 Tauri 依赖 rustup 的目标安装检查。
  const args = ['tauri', 'build'];
  if (edition === 'self-hosted') args.push('--config', 'src-tauri/tauri.self-hosted.json');
  args.push('--config', JSON.stringify(releaseConfig), '--', '--locked');
  if (edition === 'self-hosted') args.push('--no-default-features');

  const started = Date.now();
  cargo(args, { env: {
    ...process.env,
    TAURI_SIGNING_PRIVATE_KEY: keyPath,
    TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password,
    CARGO_TARGET_DIR: metadata.target_directory,
  } });

  const updates = [];
  const installers = [];
  if (os === 'darwin') {
    installers.push(requireFile(freshFiles(join(bundle, 'dmg'), started, '.dmg'), ' DMG 安装包'));
    updates.push([platform, requireFile(freshFiles(join(bundle, 'macos'), started, '.app.tar.gz'), ' macOS 更新包')]);
  } else {
    // Windows 两种安装器使用各自的签名，更新时沿用用户原先的安装方式。
    for (const [type, extension] of [['nsis', '.exe'], ['msi', '.msi']]) {
      const installer = requireFile(freshFiles(join(bundle, type), started, extension), ` ${type} 安装包`);
      installers.push(installer);
      updates.push([`${platform}-${type}`, installer]);
    }
  }

  // 先校验本轮签名完整，再归档安装包和清单。
  const platforms = {};
  const files = new Set(installers);
  for (const [key, path] of updates) {
    const signaturePath = requireFile(freshFiles(dirname(path), started, basename(path) + '.sig'), '对应的签名文件');
    const signature = readFileSync(signaturePath, 'utf8').trim();
    if (!signature) throw new Error('更新包签名为空。');
    platforms[key] = { url: `${artifactUrl}/${encodeURIComponent(artifactName(path))}`, signature };
    files.add(path);
    files.add(signaturePath);
  }
  mkdirSync(output, { recursive: true });
  for (const path of files) copyFileSync(path, join(output, artifactName(path)));
  const manifest = { version, notes: channel.notes ?? '', platforms };
  writeFileSync(join(output, manifestName), JSON.stringify(manifest, null, 2) + '\n');
  console.log(`\n打包完成：${output}\n上传安装包及签名至：${artifactUrl}/\n最后发布 ${manifestName} 至：${manifestUrl}`);
}

try {
  await release(process.argv[2]);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
