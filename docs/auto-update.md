# 自动更新配置

客户端在启动后检查更新，也可通过「设置 → 检查更新」手动触发。常用的 `cargo build-local` 和 `cargo build-sync` 生成手动更新的个人包。要提供自动更新，准备一个可直接下载文件的 HTTPS 地址，然后按以下步骤发布。 [构建环境](../README.md#从零打包桌面端)

## 1. 生成签名密钥

在客户端仓库根目录运行。新渠道生成一次，后续发布复用同一份私钥。

```sh
cargo tauri signer generate -w "$HOME/clippal-update.key"
```

客户端内置 `clippal-update.key.pub` 公钥。发布时使用 `clippal-update.key` 私钥和设定的密码。若私钥更换，原有客户端需要手动安装内置新公钥的版本。

## 2. 配置更新渠道

在 `src-tauri` 中创建 `tauri.release.json`，填入公钥文件完整文本和更新清单的 HTTPS 直链。单机版和自建版使用各自的清单地址，分别归档发布产物。

```json
{
  "bundle": { "createUpdaterArtifacts": true },
  "plugins": {
    "updater": {
      "pubkey": "公钥文件的完整文本",
      "endpoints": ["https://updates.example.com/clippal/local/latest.json"]
    }
  }
}
```

## 3. 构建签名产物

提升 `src-tauri/tauri.conf.json` 中的 `version`，同步 workspace 的应用版本和 `frontend/package.json`，再运行 `cargo update --workspace` 和 `npm --prefix frontend install --package-lock-only` 更新锁文件。

设置 `TAURI_SIGNING_PRIVATE_KEY` 为私钥路径。通过 `TAURI_SIGNING_PRIVATE_KEY_PASSWORD` 提供生成私钥时设置的密码。macOS 使用 `export` 设置环境变量，Windows PowerShell 使用 `$env:`。

```sh
# 单机版
cargo tauri build --config src-tauri/tauri.release.json -- --locked

# 自建版，release 配置使用自建版的清单地址
cargo tauri build --config src-tauri/tauri.self-hosted.json --config src-tauri/tauri.release.json -- --no-default-features --locked
```

应用内更新使用 Tauri 更新签名。公开分发时按平台配置 macOS Developer ID 签名与公证、Windows Authenticode 签名。 [Tauri 分发文档](https://v2.tauri.app/distribute/)

## 4. 发布更新清单

从构建输出获取实际文件名。首次安装使用 macOS `.dmg` 或 Windows `.exe` / `.msi`。更新清单在 macOS 引用 `.app.tar.gz`，在 Windows 引用所选的 `.exe` 或 `.msi`，签名填入相应 `.sig` 的完整文本。

```json
{
  "version": "2.0.0",
  "platforms": {
    "darwin-aarch64": {
      "url": "https://updates.example.com/clippal/local/2.0.0/ClipPal.app.tar.gz",
      "signature": "对应的 .sig 文件内容"
    }
  }
}
```

按需要增加 `darwin-x86_64`、`windows-x86_64` 等平台。`version` 与实际安装包版本一致。先上传产物并确认直链可下载，再把 `latest.json` 发布到配置的固定地址。用上一版客户端验证检查更新、下载、验签和安装。 [Tauri 自动更新文档](https://v2.tauri.app/plugin/updater/)
