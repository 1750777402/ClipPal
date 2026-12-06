# ClipPal 自动更新发布指南

适用于在 macOS 和 Windows 上发布 ClipPal 单机版或自建版。从客户端仓库根目录执行本文命令。首次构建前，先安装 Rust、Node.js 和 Tauri CLI，并准备 `src-tauri/app.config.json5`。 [桌面端打包环境与配置](../README.md#从零打包桌面端)

ClipPal 官方发行版仅提供单机版安装包。自建版需要在打包时写入自己的同步服务地址和部署配置，由部署者自行构建。部署者也可使用本文步骤为自己的自建版配置自动更新。 [自建版配置与联调](local-sync-development.md)

## 先确认安装包类型

| 打包方式 | 用户如何更新 |
| --- | --- |
| `cargo build-local` 或 `cargo build-sync` | 下载新版安装包，手动安装 |
| 使用下文的一键发布脚本打包 | 启动后自动检查，也可从「设置 → 检查更新」手动检查。发现新版后，点击「立即更新」下载安装 |

例如希望用户从 `2.0.0` 在应用内升级到 `2.0.1`，请从 `2.0.0` 开始使用发布配置打包。已经安装个人包的用户，需要先手动安装一次带更新渠道的发布版。

## 一键打包（推荐）

第一次使用时，按第 1 节生成签名密钥，或准备原来的私钥与公钥。打开已有的 `src-tauri/app.config.json5`，在 `release` 中选择自己要打包的版本并填写以下内容。两个版本的发布目录应不同。配置示例见同目录的 `app.config.example.json5`。

| 字段 | 含义 |
| --- | --- |
| `base_url` | 该版本实际的 HTTPS 发布目录，例如 `https://你的域名/clippal/local` |
| `key_path` | 签名私钥路径，默认为用户主目录下的 `clippal-update.key`，同目录需要有对应的 `.pub` 文件。Windows 绝对路径可以使用正斜杠 |
| `notes` | 本次版本的更新说明，显示在客户端更新弹窗中 |

配置完成后，在 macOS 或 Windows 终端执行对应命令。私钥需要密码时，脚本会在编译前提示输入生成密钥时设置的密码。输入时终端不会显示字符。CI 等非交互环境可以通过 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 环境变量传入密码。

```sh
# 单机版
node scripts/release-desktop.mjs local

# 自建版
node scripts/release-desktop.mjs self-hosted
```

脚本自动读取当前应用版本、内置公钥和更新地址，调用 Cargo Tauri 生成安装包及签名，然后生成 `latest.json`。例如 Apple 芯片 Mac 的单机版产物位于 `target/release-packages/local/darwin-aarch64/2.0.0/`。Windows x64 对应 `windows-x86_64`。

每个系统和架构拥有自己的更新清单，可独立发版。假设单机版的 `base_url` 为 `https://updates.example.com/clippal/local`，Apple 芯片 Mac 的上传路径如下。

- 安装包、更新包和签名上传到 `https://updates.example.com/clippal/local/darwin-aarch64/2.0.0/`。
- 最后将生成的 `latest.json` 上传到 `https://updates.example.com/clippal/local/darwin-aarch64/latest.json`，让已安装的客户端找到新版。

脚本会打印本次实际输出路径及上传地址。Windows 使用同样的方式，分别上传该平台的文件和清单。服务器或发布平台上的上传操作由发布者完成。若此前已使用公共清单地址发布过安装包，仍需维护原地址，或让用户先安装使用此脚本构建的新版。

### 使用 Gitee 发行版发布

将 `base_url` 填写为发布仓库的发行版下载入口。下文以 ClipPal 官方仓库的单机版发布为例。部署者发布自己的自建版时，填写自己管理的发布仓库地址。脚本会在附件名中加入版本类型和系统架构。

以 `2.0.0` 单机版 Apple 芯片 Mac 为例，在 Gitee 创建或打开标签为 `v2.0.0-Release` 的发行版。从脚本打印的归档目录上传安装包、更新包及签名，保留生成的文件名。最后将 `latest-local-darwin-aarch64.json` 上传到同一个发行版。

Gitee 的 `releases/download/latest/` 通过最新发行版提供附件。客户端依然使用 `https://gitee.com/ygz123/clip-pal/releases/download/latest/latest-local-darwin-aarch64.json`。每次发布后，打开这条清单地址，并测试清单里列出的更新包链接能否下载。如果同一个 Gitee 仓库发布多个系统或版本类型，最新发行版需要附上这些渠道仍在使用的清单。

后续发版时，只需按第 3 节更新版本号和锁文件，填写更新说明，重新执行对应脚本即可。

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

在 `src-tauri/app.config.json5` 中填写 `release.local` 或 `release["self-hosted"]` 的发布目录和私钥路径。脚本根据当前系统和架构自动设置对应的清单地址，并读取同名 `.pub` 公钥。

如果自建包内置了某个部署的服务地址、部署令牌和内容密钥，请将该部署的更新文件与其他部署分别发布。同一部署发新版时，继续使用对应的 `app.config.json5`，并沿用原来的本地加密密钥。 [自建版配置](local-sync-development.md)

## 3. 提升版本并构建签名安装包

例如发布 `2.0.1`，将 `src-tauri/tauri.conf.json` 的 `version`、根目录 `Cargo.toml` 的 `[workspace.package]` 版本和 `frontend/package.json` 的版本都改成 `2.0.1`。每次发布时版本号都要高于用户已安装的版本。

**macOS 终端**

```sh
cargo update --workspace
npm --prefix frontend install --package-lock-only
```

**Windows PowerShell**

```powershell
cargo update --workspace
npm.cmd --prefix frontend install --package-lock-only
```

如果两个渠道使用不同私钥，在各自配置中填写对应路径。macOS 和 Windows 使用相同的打包命令，由脚本验证签名密码后开始编译。

```sh
# 单机版
node scripts/release-desktop.mjs local

# 自建版
node scripts/release-desktop.mjs self-hosted
```

在 macOS 上打包 macOS 版，在 Windows 上打包 Windows 版。脚本读取当前 Rust 工具链的原生架构，调用 Cargo Tauri 的默认原生打包方式，自动将产物归档至 `target/release-packages/<版本类型>/<系统架构>/<版本号>/`，以构建输出为准。

Tauri 更新签名用于应用内验签。公开分发时，可按平台要求另行配置 macOS Developer ID 签名与公证，或 Windows Authenticode 签名。 [Tauri 分发文档](https://v2.tauri.app/distribute/)

## 4. 上传更新文件，再更新清单

根据构建输出找到下列文件。签名文件的名称末尾是 `.sig`，每个签名对应一个具体的更新文件。

| 系统 | 首次安装使用 | `latest.json` 中的下载地址指向 |
| --- | --- | --- |
| macOS | `.dmg`，打开后将 ClipPal 拖到「应用程序」 | `.app.tar.gz`，配套签名为 `.app.tar.gz.sig` |
| Windows | NSIS 的 `-setup.exe` 或 WiX 的 `.msi` | 对应的 `-setup.exe` 或 `.msi`，配套签名为 `.exe.sig` 或 `.msi.sig` |

下面是脚本生成的 Apple 芯片 Mac 单机版 `2.0.1` 清单示例。Windows 会生成独立清单，其中包含 NSIS 和 MSI 对应的下载链接及签名。

```json
{
  "version": "2.0.1",
  "notes": "优化设置页提示和文件卡片显示。",
  "platforms": {
    "darwin-aarch64": {
      "url": "https://updates.example.com/clippal/local/darwin-aarch64/2.0.1/ClipPal.app.tar.gz",
      "signature": "替换为 ClipPal.app.tar.gz.sig 的完整内容"
    }
  }
}
```

先上传安装文件和更新文件，确认链接打开后能直接下载。最后上传脚本生成的 `latest.json`，替换本平台固定地址上的清单。仓库根目录的 `latest.json` 仍记录旧版信息。已安装的客户端会从打包时写入的线上地址读取清单。 [Tauri 自动更新文档](https://v2.tauri.app/plugin/updater/)

## 5. 用上一版验证更新

1. 在 Windows 和 macOS 上各安装一份带同一更新渠道的上一版客户端，例如 `2.0.0`。需要同时发布单机版和自建版时，分别验证各自的渠道。
2. 启动客户端，等待更新提示，或打开「设置 → 检查更新」。确认它显示已发布的版本和更新说明。
3. 点击「立即更新」，确认下载和验签通过。macOS 更新完成后由应用重启，Windows 由安装程序接管。再次打开「设置 → 检查更新」，确认当前版本已经变为新版。

| 遇到的问题 | 检查哪里 |
| --- | --- |
| 更新签名密码与私钥不匹配 | 核对对应版本的 `key_path`，然后输入生成这把私钥时设置的密码。已经启用的更新渠道需要保留原密钥才能继续为已安装的客户端签发更新 |
| 显示「此安装包采用手动更新」 | 确认测试用的旧包通过第 3 步的发布命令构建。在 macOS 上从「应用程序」启动完整的 ClipPal |
| 显示已是最新版，或找不到当前系统的安装包 | 打开该渠道的线上清单，核对 `version` 是否更高，`platforms` 是否包含当前系统和架构。若使用 CDN，检查是否仍返回旧清单 |
| 下载或验签失败 | 核对链接返回的文件、清单中的签名、旧包内置公钥和本次签名私钥。重新构建后，发布新产物对应的签名 |

后续发版从第 3 步开始。继续使用原来的签名密钥和固定清单地址，让已安装的旧版能够找到新版。
