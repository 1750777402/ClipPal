# 自建版配置与本机联调

自建版支持 HTTP 和 HTTPS。本机可以直连 Spring Boot，跨设备联调可通过 Nginx 转发。 [服务端仓库](https://gitee.com/ygz123/clip-pal-sync)

## 启动服务端

1. 启动 MySQL 8，创建或选中 `clip_pal_sync`，执行服务端的 `sql/init.sql`。
2. 首次配置时，将服务端的 `src/main/resources/application-dev.yml` 复制到服务端工程根目录，文件名仍为 `application-dev.yml`。在根目录的配置里填写 `spring.datasource`、`clip-pal.security.deployment-token` 和 `clip-pal.sync.content-key`。需要同步图片和文件时，在同一文件内启用并填写 `clip-pal.oss`。
3. 在 IDEA 中选择 JDK 21，工作目录设为服务端工程根目录，运行 `ClipPalSyncApplication` 的 `main`。也可在该目录执行 `./mvnw spring-boot:run`，Windows 使用 `.\mvnw.cmd spring-boot:run`。默认启用 `dev`。
4. 用 Spring Boot 实际监听的地址和端口访问 `/actuator/health`，例如 `http://127.0.0.1:8080/actuator/health`，确认响应中的 `status` 为 `UP`。

## 配置客户端

首次配置时，把样例复制为 `src-tauri/app.config.json5`。在 `cloud_sync` 中设置以下字段。 [配置样例](../src-tauri/app.config.example.json5)

| 字段 | 本机设置 |
| --- | --- |
| `enabled` | `true` |
| `domain` | 本机直连填 Spring Boot 的实际地址和端口，例如 `"http://127.0.0.1:8080"`。通过 Nginx 转发时填写客户端能访问的 Nginx 入口，例如 `"http://192.168.1.12"` |
| `deployment_token` | 与服务端 `clip-pal.security.deployment-token` 相同 |

沿用现有数据时，保留客户端的 `app_secret.secret_key`，服务端填写解混淆后的值，Base64 解码后应为 32 字节。全新部署可运行下面两条命令，分别生成部署令牌和内容密钥。第二条避开客户端会替换的字符，生成结果可直接填入客户端的 `app_secret.secret_key` 和服务端的 `clip-pal.sync.content-key`。

```sh
node -e "console.log(require('node:crypto').randomBytes(32).toString('hex'))"
node -e "
const { randomBytes } = require('node:crypto')
let key
do {
  key = randomBytes(32).toString('base64')
} while (/[jWQICJUd]/.test(key))
console.log(key)
"
```

修改打包配置后，退出旧客户端，再从客户端仓库根目录运行 `cargo dev-sync`。生成安装包使用 `cargo build-sync`。

## 通过 Nginx 连接云同步服务

客户端的 `cloud_sync.domain` 填 Nginx 的访问入口，Nginx 的 `proxy_pass` 填 Spring Boot 的监听地址和端口。Nginx 和 Spring Boot 直接运行在同一台机器上时，上游地址可以用 `127.0.0.1`。分开部署时，填写 Nginx 能访问的 Spring Boot 地址。 [服务端 Nginx 配置指南](https://gitee.com/ygz123/clip-pal-sync/blob/main/docs/nginx.md)

按实际部署替换下表中的协议、IP、域名和端口。HTTP 的 `80` 和 HTTPS 的 `443` 可以省略，其他端口需写出。若 Nginx 运行在容器中并将端口发布到宿主机，客户端填写宿主机对外开放的端口。

| Nginx 入口 | `cloud_sync.domain` 示例 |
| --- | --- |
| 与 Nginx 在同一台机器，HTTP 入口为 `80` | `http://127.0.0.1` |
| 同一局域网的另一台机器，HTTP 入口为 `80` | `http://192.168.1.12` |
| 局域网 HTTP 入口使用 `18080` | `http://192.168.1.12:18080` |
| 域名提供 HTTPS 入口 | `https://sync.example.com` |

在客户端所在的设备上，用浏览器打开 Nginx 入口的 `/actuator/health`，例如 `http://192.168.1.12:18080/actuator/health`。响应中的 `status` 为 `UP` 后，按上表填写 `cloud_sync.domain`，再重新启动或构建客户端。同步请求和 SSE 共用该入口。若入口使用 HTTPS，直接填写 `https://` 地址，客户端遇到 HTTP 跳转时会结束请求。

## 手动验证

1. 打开「设置 → 云同步」，确认开关已开启并已连接。复制一条测试文本，检查本机列表和服务端的 `clip_record`、`clip_sync_change`，应看到对应记录与 `upsert` 动作。
2. 停止服务端后再复制，恢复服务后确认动作补传。删除测试记录，检查 `clip_sync_change` 是否新增 `delete`。
3. 用第二台设备连接同一个服务端，确认能收到新增和删除。启用 OSS 时，同时用一张图片和一个小文件验证上传、下载和打开。 [云同步设计](cloud-sync-design.md)
