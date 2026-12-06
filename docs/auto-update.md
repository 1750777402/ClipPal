# ClipPal 自动更新发布指南

适用于在 macOS 和 Windows 上发布 ClipPal 单机版或自建版。从客户端仓库根目录执行本文命令。首次构建前，先安装 Rust、Node.js 和 Tauri CLI，并准备 `src-tauri/app.config.json5`。 [桌面端打包环境与配置](../README.md#从零打包桌面端)

## 先确认安装包类型

| 打包方式 | 用户如何更新 |
| --- | --- |
| `cargo build-local` 或 `cargo build-sync` | 下载新版安装包，手动安装 |
| 使用下文的发布配置打包 | 启动后自动检查，也可从「设置 → 检查更新」手动检查。发现新版后，点击「立即更新」下载安装 |

例如希望用户从 `2.0.0` 在应用内升级到 `2.0.1`，请从 `2.0.0` 开始使用发布配置打包。已经安装个人包的用户，需要先手动安装一次带更新渠道的发布版。

## 1. 生成更新签名密钥

为新的更新渠道生成一次密钥。已有发布版且希望其继续收到更新时，沿用旧版内置公钥对应的私钥。

**macOS 终端**

```sh
cargo tauri signer generate -w "$HOME/clippal-update.key"
```

**Windows PowerShell**

```powershell
cargo tauri signer generate -w "$env:USERPROFILE\clippal-update.key"
```

按终端提示设置密码。命令会在用户主目录生成两份文件。

| 文件 | 用途 |
| --- | --- |
| `clippal-update.key` | 私钥。打包时用它给更新文件签名。将私钥和密码保存在安全位置，两个系统的构建机器都需要使用对应渠道的私钥 |
| `clippal-update.key.pub` | 公钥。将文件内容写入发布配置，客户端用它验证下载的更新文件 |

若私钥丢失或更换，已安装的客户端仍信任旧公钥，用户需要手动安装一次内置新公钥的版本。

## 2. 配置固定的更新地址

准备一个能通过 HTTPS 直接下载文件的位置，例如 Gitee Release、对象存储或自己部署的静态站点。客户端每次都访问同一个 `latest.json` 地址。每次发布时用新版清单替换它，新版安装文件则放在带版本号的目录中。

单机版创建 `src-tauri/tauri.release.local.json`，填入对应的公钥和清单地址。

```json
{
  "bundle": {
    "createUpdaterArtifacts": true
  },
  "plugins": {
    "updater": {
      "pubkey": "替换为 clippal-update.key.pub 的完整内容",
      "endpoints": ["https://updates.example.com/clippal/local/latest.json"]
    }
  }
}
```

自建版创建 `src-tauri/tauri.release.self-hosted.json`，使用相同结构，将地址改为自己的自建版地址，例如 `https://updates.example.com/clippal/self-hosted/latest.json`，并填写该渠道的公钥。发布同一版本的 Windows 和 macOS 包时，同一渠道的两个平台共用一个更新清单。

如果自建包内置了某个部署的服务地址、部署令牌和内容密钥，请将该部署的更新文件与其他部署分别发布。同一部署发新版时，继续使用对应的 `app.config.json5`，并沿用原来的本地加密密钥。 [自建版配置](local-sync-development.md)

## 3. 提升版本并构建签名安装包

例如发布 `2.0.1`，将 `src-tauri/tauri.conf.json` 的 `version`、根目录 `Cargo.toml` 的 `[workspace.package]` 版本和 `frontend/package.json` 的版本都改成 `2.0.1`。每次发布时版本号都要高于用户已安装的版本。

**macOS 终端**

```sh
cargo update --workspace
npm --prefix frontend install --package-lock-only

export TAURI_SIGNING_PRIVATE_KEY="$HOME/clippal-update.key"
printf '请输入更新签名私钥密码：'
read -r -s TAURI_SIGNING_PRIVATE_KEY_PASSWORD
printf '\n'
export TAURI_SIGNING_PRIVATE_KEY_PASSWORD
```

**Windows PowerShell**

```powershell
cargo update --workspace
npm.cmd --prefix frontend install --package-lock-only

$env:TAURI_SIGNING_PRIVATE_KEY = "$env:USERPROFILE\clippal-update.key"
$signingPassword = Read-Host '请输入更新签名私钥密码' -AsSecureString
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = [System.Net.NetworkCredential]::new('', $signingPassword).Password
Remove-Variable signingPassword
```

如果两个渠道使用不同私钥，每次打包前在当前终端设置该渠道的私钥路径和密码。然后按要发布的版本运行对应命令。这两条命令在 macOS 和 Windows 上相同。

```sh
# 单机版
cargo tauri build --config src-tauri/tauri.release.local.json -- --locked

# 自建版
cargo tauri build --config src-tauri/tauri.self-hosted.json --config src-tauri/tauri.release.self-hosted.json -- --no-default-features --locked
```

在 macOS 上打包 macOS 版，在 Windows 上打包 Windows 版。默认使用当前 Rust 工具链的目标架构。产物通常在 `target/release/bundle/`。如果指定了 `--target`，在 `target/<目标>/release/bundle/` 查找，以构建输出为准。两个版本的文件名可能相同，构建完一个版本后，把它的安装文件和签名一起移到该版本的发布目录，再构建另一个版本。

Tauri 更新签名用于应用内验签。公开分发时，可按平台要求另行配置 macOS Developer ID 签名与公证，或 Windows Authenticode 签名。 [Tauri 分发文档](https://v2.tauri.app/distribute/)

## 4. 上传更新文件，再更新清单

根据构建输出找到下列文件。签名文件的名称末尾是 `.sig`，每个签名对应一个具体的更新文件。

| 系统 | 首次安装使用 | `latest.json` 中的下载地址指向 |
| --- | --- | --- |
| macOS | `.dmg`，打开后将 ClipPal 拖到「应用程序」 | `.app.tar.gz`，配套签名为 `.app.tar.gz.sig` |
| Windows | NSIS 的 `-setup.exe` 或 WiX 的 `.msi` | 对应的 `-setup.exe` 或 `.msi`，配套签名为 `.exe.sig` 或 `.msi.sig` |

下面是单机版 `2.0.1` 的清单示例，包含 Apple 芯片 Mac 和 64 位 Windows。将链接换成实际文件的 HTTPS 直链，签名填入对应 `.sig` 文件中的完整字符串。只添加已发布的架构。Intel Mac 使用 `darwin-x86_64`，Windows ARM64 使用 `windows-aarch64`。

清单只有一个 `version`，其中每个系统的下载文件都要对应这个版本。如果两个系统分开打包，等本次要发布的文件都准备好，再替换线上清单。

```json
{
  "version": "2.0.1",
  "notes": "优化设置页提示和文件卡片显示。",
  "platforms": {
    "darwin-aarch64": {
      "url": "https://updates.example.com/clippal/local/2.0.1/ClipPal.app.tar.gz",
      "signature": "替换为 ClipPal.app.tar.gz.sig 的完整内容"
    },
    "windows-x86_64": {
      "url": "https://updates.example.com/clippal/local/2.0.1/ClipPal_2.0.1_x64-setup.exe",
      "signature": "替换为对应 EXE 的 .sig 文件完整内容"
    }
  }
}
```

先上传安装文件和更新文件，确认链接打开后能直接下载。最后上传 `latest.json`，替换步骤 2 中固定地址上的清单。仓库根目录的 `latest.json` 仍记录旧版信息。已安装的客户端会从打包时写入的线上地址读取清单。 [Tauri 自动更新文档](https://v2.tauri.app/plugin/updater/)

## 5. 用上一版验证更新

1. 在 Windows 和 macOS 上各安装一份带同一更新渠道的上一版客户端，例如 `2.0.0`。需要同时发布单机版和自建版时，分别验证各自的渠道。
2. 启动客户端，等待更新提示，或打开「设置 → 检查更新」。确认它显示已发布的版本和更新说明。
3. 点击「立即更新」，确认下载和验签通过。macOS 更新完成后由应用重启，Windows 由安装程序接管。再次打开「设置 → 检查更新」，确认当前版本已经变为新版。

| 遇到的问题 | 检查哪里 |
| --- | --- |
| 显示「此安装包采用手动更新」 | 确认测试用的旧包通过第 3 步的发布命令构建。在 macOS 上从「应用程序」启动完整的 ClipPal |
| 显示已是最新版，或找不到当前系统的安装包 | 打开该渠道的线上清单，核对 `version` 是否更高，`platforms` 是否包含当前系统和架构。若使用 CDN，检查是否仍返回旧清单 |
| 下载或验签失败 | 核对链接返回的文件、清单中的签名、旧包内置公钥和本次签名私钥。重新构建后，发布新产物对应的签名 |

后续发版从第 3 步开始。继续使用原来的签名密钥和固定清单地址，让已安装的旧版能够找到新版。
