# ClipPal

ClipPal 是基于 Tauri 2、Rust 和 Vue 3 的桌面剪贴板管理器。支持文本、图片、文件和目录历史，以及搜索、置顶、快捷键和自动粘贴。

| 版本 | 功能 |
| --- | --- |
| 单机版 | 在当前电脑使用剪贴板历史，开箱即用 |
| 自建版 | 在单机功能上增加多端同步，连接自己部署的 ClipPal Sync。文本可直接同步，图片和单个文件需要服务端启用 OSS |

**官方发行版仅提供单机版安装包。** 请下载与你的系统和架构匹配的安装包。 [下载单机版](https://gitee.com/ygz123/clip-pal/releases)

自建版需要在打包时写入你自己的同步服务地址和部署配置，请按下文从源码自行打包。 [自建版配置与联调](docs/local-sync-development.md)

macOS 自动粘贴需要系统辅助功能权限，可在 ClipPal 的「设置 → 自动粘贴」中请求授权。

## 从零打包桌面端

### 1. 准备环境

安装 Node.js LTS（含 npm）、Rust 稳定版和 Git。从 ZIP 下载源码时可跳过 Git。

- macOS 安装 Xcode Command Line Tools（`xcode-select --install`）。
- Windows 安装 Visual Studio Build Tools 的「使用 C++ 的桌面开发」，包含 MSVC 和 Windows SDK，并确认已安装 Edge WebView2 Runtime。Rust 使用 MSVC 工具链。 [Tauri 环境要求](https://v2.tauri.app/start/prerequisites/)

在终端执行以下命令。有源码时直接进入客户端仓库根目录，从安装依赖开始。Windows PowerShell 若拦截 `npm`，使用 `npm.cmd`。

```sh
git clone --branch v2.0.0 https://gitee.com/ygz123/clip-pal.git
cd clip-pal
npm --prefix frontend ci
cargo install tauri-cli --version 2.9.4 --locked
```

### 2. 准备配置

首次构建时，把 `src-tauri/app.config.example.json5` 复制为同目录的 `app.config.json5`。全新的单机版可使用样例值。已有历史时，沿用原来的 `app_secret.secret_key`。

自建版还需填写服务地址、部署令牌和内容密钥。同步地址支持 HTTP 和 HTTPS。本机调试可用 `http://127.0.0.1:8080`，跨设备联调可填写其他设备能访问的 Nginx 地址。 [自建版配置与联调](docs/local-sync-development.md)

### 3. 构建和安装

在目标系统上，从仓库根目录运行对应命令。

| 版本 | 打包命令 |
| --- | --- |
| 单机版 | `cargo build-local` |
| 自建版 | `cargo build-sync` |

安装包在 `target/release/bundle/`。macOS 打开 `dmg/` 下的 `.dmg`，将应用拖到「应用程序」。Windows 运行 `nsis/` 下的 `.exe` 或 `msi/` 下的 `.msi`。

两个版本共用应用标识和数据目录。切换前先退出原应用。需要保留两个构建产物时，在下一次构建前将安装包复制到不同目录。以上命令生成手动更新的个人包。 [自动更新发布](docs/auto-update.md)

## 日常开发

| 用途 | 从客户端仓库根目录执行 |
| --- | --- |
| 启动单机版 | `cargo dev-local` |
| 启动自建版 | `cargo dev-sync` |
| 检查 Rust 工作区 | `cargo check --workspace --locked` |
| 检查自建版编译 | `cargo check -p ClipPal --no-default-features --features self-hosted --locked` |
| 构建前端 | `npm --prefix frontend run build` |

开发版和安装版使用相同的数据目录。macOS 的根目录是 `~/Library/Application Support/ClipPal`，Windows 是 `%LOCALAPPDATA%\ClipPal\data`。SQLite 位于根目录下的 `data/clip_record.db`。

## 项目文档

- 版本依赖、仓库关系和模块职责。[项目架构](docs/2.0.0-architecture.md)
- 本地记录、资源表与内容去重。[单机数据库](docs/local-database-v2.md)
- 同步动作、游标、SSE 和附件传输。[云同步设计](docs/cloud-sync-design.md)

## 项目运行实例图

<img src="assets/1.png" alt="主弹窗" width="240"> <img src="assets/2.png" alt="设置窗口" width="240">

## 云同步服务端代码
  https://gitee.com/ygz123/clip-pal-sync

## 开源协议

[Apache License 2.0](LICENSE)
