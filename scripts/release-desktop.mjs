// 发布版打包入口。使用同一套 Cargo Tauri 配置，自动生成更新清单。
import { spawnSync } from 'node:child_process';
import { copyFileSync, existsSync, mkdirSync, readFileSync, readdirSync, statSync, writeFileSync } from 'node:fs';
import { homedir } from 'node:os';
import { basename, dirname, join, resolve } from 'node:path';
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

function release(edition) {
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
  // 密码通过当前终端环境变量传入，无密码密钥可直接打包。
  const password = process.env.TAURI_SIGNING_PRIVATE_KEY_PASSWORD ?? '';

  const version = readJson(join(repo, 'src-tauri', 'tauri.conf.json')).version;
  const frontendVersion = readJson(join(repo, 'frontend', 'package.json')).version;
  const metadata = JSON.parse(cargo(['metadata', '--no-deps', '--locked', '--format-version', '1'], { encoding: 'utf8', stdio: ['ignore', 'pipe', 'inherit'] }));
  const appVersion = metadata.packages.find(pkg => pkg.name === 'ClipPal')?.version;
  if (!/^\d+\.\d+\.\d+$/.test(version) || version !== appVersion || version !== frontendVersion) {
    throw new Error('请先统一桌面应用、Cargo 和前端的版本号，并更新锁文件。');
  }

  // 在当前系统上生成该架构的安装包，各平台拥有独立的更新清单。
  const os = process.platform === 'darwin' ? 'darwin' : process.platform === 'win32' ? 'windows' : undefined;
  const arch = { arm64: 'aarch64', x64: 'x86_64' }[process.arch];
  if (!os || !arch) throw new Error('请选择 macOS 或 Windows 的 64 位构建环境。');
  const target = os === 'darwin' ? `${arch}-apple-darwin` : `${arch}-pc-windows-msvc`;
  const platform = `${os}-${arch}`;
  const output = join(metadata.target_directory, 'release-packages', edition, platform, version);
  const bundle = join(metadata.target_directory, target, 'release', 'bundle');
  const releaseConfig = {
    bundle: { createUpdaterArtifacts: true },
    plugins: { updater: {
      pubkey: readFileSync(keyPath + '.pub', 'utf8').trim(),
      endpoints: [`${base}/${platform}/latest.json`],
    } },
  };
  console.log(`正在构建 ClipPal ${version} / ${edition} / ${platform}`);
  const args = ['tauri', 'build', '--target', target];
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
    platforms[key] = { url: `${base}/${platform}/${version}/${encodeURIComponent(basename(path))}`, signature };
    files.add(path);
    files.add(signaturePath);
  }
  mkdirSync(output, { recursive: true });
  for (const path of files) copyFileSync(path, join(output, basename(path)));
  const manifest = { version, notes: channel.notes ?? '', platforms };
  writeFileSync(join(output, 'latest.json'), JSON.stringify(manifest, null, 2) + '\n');
  console.log(`\n打包完成：${output}\n上传安装包及签名至：${base}/${platform}/${version}/\n最后发布 latest.json 至：${base}/${platform}/latest.json`);
}

try {
  release(process.argv[2]);
} catch (error) {
  console.error(error.message);
  process.exitCode = 1;
}
