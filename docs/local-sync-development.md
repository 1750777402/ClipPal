# 自建版配置与本机联调

自建版支持 HTTP 和 HTTPS。本机调试可用 `http://127.0.0.1:8080`，跨设备联调可填写服务所在设备的局域网地址。使用 Nginx 提供 HTTPS 时，由 Nginx 转发到 Spring Boot 的 HTTP 端口。 [服务端仓库](https://gitee.com/ygz123/clip-pal-sync)

## 启动服务端

1. 启动 MySQL 8，创建或选中 `clip_pal_sync`，执行服务端的 `sql/init.sql`。
2. 首次配置时，将服务端的 `src/main/resources/application-dev.yml` 复制到服务端工程根目录，文件名仍为 `application-dev.yml`。在根目录的配置里填写 `spring.datasource`、`clip-pal.security.deployment-token` 和 `clip-pal.sync.content-key`。需要同步图片和文件时，在同一文件内启用并填写 `clip-pal.oss`。
3. 在 IDEA 中选择 JDK 21，工作目录设为服务端工程根目录，运行 `ClipPalSyncApplication` 的 `main`。也可在该目录执行 `./mvnw spring-boot:run`，Windows 使用 `.\mvnw.cmd spring-boot:run`。默认启用 `dev`。
4. 访问 `http://127.0.0.1:8080/actuator/health`，确认返回 `{"status":"UP"}`。

## 配置客户端

首次配置时，把样例复制为 `src-tauri/app.config.json5`。在 `cloud_sync` 中设置以下字段。 [配置样例](../src-tauri/app.config.example.json5)

| 字段 | 本机设置 |
| --- | --- |
| `enabled` | `true` |
| `domain` | 同步服务地址，例如 `"http://127.0.0.1:8080"` 或 `"http://192.168.1.13:8080"` |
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

修改打包配置后，退出旧客户端，再从客户端仓库根目录运行 `cargo dev-sync`。

## 手动验证

1. 打开「设置 → 云同步」，确认开关已开启并已连接。复制一条测试文本，检查本机列表和服务端的 `clip_record`、`clip_sync_change`，应看到对应记录与 `upsert` 动作。
2. 停止服务端后再复制，恢复服务后确认动作补传。删除测试记录，检查 `clip_sync_change` 是否新增 `delete`。
3. 用第二台设备连接同一个服务端，确认能收到新增和删除。启用 OSS 时，同时用一张图片和一个小文件验证上传、下载和打开。 [云同步设计](cloud-sync-design.md)
