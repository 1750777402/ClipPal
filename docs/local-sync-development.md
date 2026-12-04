# 自建版配置与本机联调

自建版支持 HTTP 和 HTTPS。本机可以直连 Spring Boot，跨设备联调可通过 Nginx 转发。 [服务端仓库](https://gitee.com/ygz123/clip-pal-sync)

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
| `domain` | 本机直连填 `"http://127.0.0.1:8080"`，跨设备填 Nginx 入口，例如 `"http://192.168.1.12"` |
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

## 同一 Wi-Fi 下通过 Nginx 联调

Windows 客户端访问 Mac 的局域网 IP 和 HTTP 默认端口 80，Nginx 转发给 Mac 上的 Spring Boot 8080 端口。

```nginx
server {
    listen 80;
    client_max_body_size 12m;

    location / {
        proxy_pass http://host.docker.internal:8080;
        proxy_http_version 1.1;
        proxy_set_header Connection "";
        proxy_buffering off;
        proxy_read_timeout 60s;
    }
}
```

在 macOS 上通过 Docker Desktop 运行 Nginx 时，将上面的配置放到容器的 `/etc/nginx/conf.d/default.conf`，并发布端口 `-p 80:80`。在 Docker Desktop 的 Settings → Advanced 中启用 **Allow privileged port forwarding to external machines**，让局域网设备能访问 Mac 的 80 端口。如果 Nginx 直接运行在 Mac 上，将上游改为 `http://127.0.0.1:8080`。

在 Windows PowerShell 运行 `curl.exe http://192.168.1.12/actuator/health`，返回 `UP` 后，将客户端 `cloud_sync.domain` 设为 `http://192.168.1.12`。请使用 Mac 当前的局域网 IP。同步接口和 SSE 都通过此入口访问。

## 手动验证

1. 打开「设置 → 云同步」，确认开关已开启并已连接。复制一条测试文本，检查本机列表和服务端的 `clip_record`、`clip_sync_change`，应看到对应记录与 `upsert` 动作。
2. 停止服务端后再复制，恢复服务后确认动作补传。删除测试记录，检查 `clip_sync_change` 是否新增 `delete`。
3. 用第二台设备连接同一个服务端，确认能收到新增和删除。启用 OSS 时，同时用一张图片和一个小文件验证上传、下载和打开。 [云同步设计](cloud-sync-design.md)
