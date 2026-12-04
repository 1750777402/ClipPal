//! 同步 API 请求和 SSE 共用部署令牌及连接池。连接绑定到一个已验证的部署地址。
use super::{protocol::*, StreamEvent, SyncError, SyncTransport, TransferProgress};
use crate::auth::SyncConnection;
use async_trait::async_trait;
use reqwest::{header, Client, Method, Response};
use serde::{de::DeserializeOwned, Serialize};
use std::time::Duration;

const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const SSE_IDLE: Duration = Duration::from_secs(45);
const MAX_BODY: usize = 16 * 1024 * 1024;
const MAX_SSE_LINE: usize = 8 * 1024;

/// 同步服务的 HTTP 和 HTTPS 传输。商业版可以另接账号和令牌更新的实现。
pub struct HttpsTransport {
    http: Client,
    connection: SyncConnection,
}

impl HttpsTransport {
    /// 禁止重定向，确保令牌和剪贴板密文始终发给已配置的部署。
    pub fn new(connection: SyncConnection) -> Result<Self, SyncError> {
        let http = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(10))
            .build()
            .map_err(network_error)?;
        Ok(Self { http, connection })
    }

    /// 为 JSON 和 SSE 请求设置统一认证头，并收敛HTTP状态分类。
    async fn send(
        &self, method: Method, path: &str, body: Option<&(impl Serialize + Sync)>,
        accept: &str, timeout: Duration,
    ) -> Result<Response, SyncError> {
        let url = self.connection.request_url(path).map_err(SyncError::Blocked)?;
        let use_query = method == Method::GET;
        let mut authorization = header::HeaderValue::from_str(&self.connection.authorization())
            .map_err(|_| SyncError::Blocked("同步认证头格式无效".into()))?;
        authorization.set_sensitive(true);
        let mut request = self.http.request(method, url)
            .header(header::AUTHORIZATION, authorization)
            .header(header::ACCEPT, accept)
            .timeout(timeout);
        if let Some(body) = body {
            request = if use_query { request.query(body) } else { request.json(body) };
        }
        let response = request.send().await.map_err(network_error)?;
        if !response.status().is_success() {
            return Err(response_error(response.status(), "HTTP"));
        }
        Ok(response)
    }

    /// 边读边限制响应大小，避免错误或异常响应占据过多内存。
    async fn json<T: DeserializeOwned>(
        &self, method: Method, path: &str, body: Option<&(impl Serialize + Sync)>,
    ) -> Result<T, SyncError> {
        let mut response = self.send(method, path, body, "application/json", REQUEST_TIMEOUT).await?;
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(network_error)? {
            if chunk.len() > MAX_BODY - bytes.len() {
                return Err(SyncError::Blocked("同步响应超过大小限制".into()));
            }
            bytes.extend_from_slice(&chunk);
        }
        decode_api_data(&bytes)
    }
}

/// HTTP 状态与响应业务码共用重试规则，错误消息只记录状态码。
fn response_error(status: reqwest::StatusCode, source: &str) -> SyncError {
    if status.is_server_error() || matches!(status.as_u16(), 408 | 429) {
        SyncError::Retry(format!("同步服务暂时不可用（{source} {status}）"))
    } else {
        SyncError::Blocked(format!("同步请求被拒绝（{source} {status}）"))
    }
}

/// 校验外层业务码，再解包数据。HTTP 成功和 SSE 事件均走这里。
fn decode_api_data<T: DeserializeOwned>(bytes: &[u8]) -> Result<T, SyncError> {
    let response: ApiResponse<T> = serde_json::from_slice(bytes)
        .map_err(|_| SyncError::Blocked("同步响应格式无效".into()))?;
    if response.code != 200 {
        let status = reqwest::StatusCode::from_u16(response.code)
            .map_err(|_| SyncError::Blocked("同步响应状态码无效".into()))?;
        return Err(response_error(status, "业务码"));
    }
    response.data.ok_or_else(|| SyncError::Blocked("同步响应缺少业务数据".into()))
}

/// 只记录错误类型，避免第三方错误体或 URL 被日志输出。
fn network_error(error: reqwest::Error) -> SyncError {
    let detail = if error.is_timeout() { "请求超时" } else { "连接或读取失败" };
    SyncError::Retry(format!("同步网络异常：{detail}"))
}

/// OSS 返回的诊断编号可关联控制台日志。只接受编号字符，避免把签名 URL 或响应内容写入日志。
fn oss_error(status: reqwest::StatusCode, headers: &header::HeaderMap, action: &str) -> SyncError {
    let diagnostic = |name| {
        headers.get(name).and_then(|value| value.to_str().ok()).filter(|value| {
            !value.is_empty() && value.len() <= 64
                && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-')
        })
    };
    let code = diagnostic("x-oss-ec");
    let mut message = format!("OSS {action}失败（HTTP {status}）");
    if let Some(code) = code {
        message.push_str(&format!("，错误码 {code}"));
    }
    if let Some(request_id) = diagnostic("x-oss-request-id") {
        message.push_str(&format!("，请求 ID {request_id}"));
    }

    // 权限和签名配置错误进入低频复查。未知的 403 仍可重新申请短期签名后重试。
    match (status, code) {
        (reqwest::StatusCode::FORBIDDEN, Some("0003-00000001")) => {
            message.push_str("，请检查部署凭据对对象前缀的 RAM 授权");
            SyncError::Blocked(message)
        }
        (reqwest::StatusCode::FORBIDDEN, Some("0002-00000201")) => {
            message.push_str("，请检查 OSS 预签名与请求头是否一致");
            SyncError::Blocked(message)
        }
        _ => SyncError::Retry(message),
    }
}

#[async_trait]
impl SyncTransport for HttpsTransport {
    async fn limits(&self) -> Result<SyncLimits, SyncError> {
        self.json(Method::GET, "sync/limits", None::<&()>).await
    }

    async fn put_attachment(&self, attachment: &Attachment, bytes: Vec<u8>, progress: std::sync::Arc<TransferProgress>) -> Result<(), SyncError> {
        let grant: AttachmentUrl = self.json(Method::POST, "sync/attachments/upload-url",
            Some(&serde_json::json!({ "object_id": attachment.object_id, "size": attachment.size }))).await?;
        // 使用固定长度的分块请求。进度在 HTTP 客户端消费这些字节时更新。
        let payload = reqwest::Body::wrap_stream(futures_util::stream::unfold(
            (bytes, 0usize, progress),
            |(bytes, sent, progress)| async move {
                if sent == bytes.len() { return None; }
                let end = (sent + 64 * 1024).min(bytes.len());
                let chunk = bytes[sent..end].to_vec();
                progress(end as u64);
                Some((Ok::<_, std::io::Error>(chunk), (bytes, end, progress)))
            },
        ));
        let mut request = self.http.put(attachment_url(&grant.url)?)
            .body(payload).timeout(REQUEST_TIMEOUT);
        for (name, value) in grant.headers {
            request = request.header(name, value);
        }
        let response = request.send().await.map_err(network_error)?;
        // 上一次 PUT 可能成功但响应丢失。提交动作前服务端还会核验对象。
        if response.status().is_success() || response.status() == reqwest::StatusCode::CONFLICT {
            return Ok(());
        }
        Err(oss_error(response.status(), response.headers(), "上传"))
    }

    async fn get_attachment(&self, attachment: &Attachment, progress: &TransferProgress) -> Result<Vec<u8>, SyncError> {
        let grant: AttachmentUrl = self.json(Method::POST, "sync/attachments/download-url",
            Some(&serde_json::json!({ "object_id": attachment.object_id, "size": attachment.size }))).await?;
        let mut response = self.http.get(attachment_url(&grant.url)?).timeout(REQUEST_TIMEOUT)
            .send().await.map_err(network_error)?;
        if !response.status().is_success() {
            return Err(oss_error(response.status(), response.headers(), "下载"));
        }
        let mut data = Vec::with_capacity(attachment.size);
        while let Some(chunk) = response.chunk().await.map_err(network_error)? {
            if chunk.len() > attachment.size - data.len() {
                return Err(SyncError::Blocked("附件超过声明大小".into()));
            }
            data.extend_from_slice(&chunk);
            progress(data.len() as u64);
        }
        if data.len() != attachment.size {
            return Err(SyncError::Retry("附件未下载完整".into()));
        }
        Ok(data)
    }

    async fn upload(&self, request: &UploadRequest) -> Result<UploadResponse, SyncError> {
        self.json(Method::POST, "sync/operations", Some(request)).await
    }

    async fn pull(&self, request: &PullRequest) -> Result<PullPage, SyncError> {
        self.json(Method::GET, "sync/changes", Some(request)).await
    }

    async fn listen(
        &self, notify: &(dyn Fn(StreamEvent) + Send + Sync),
    ) -> Result<(), SyncError> {
        // SSE 需要长连接。连接后用独立的空闲超时识别半断开和心跳缺失。
        let mut response = tokio::time::timeout(REQUEST_TIMEOUT, self.send(
            Method::GET, "sync/events", None::<&()>, "text/event-stream",
            Duration::from_secs(24 * 3600),
        )).await.map_err(|_| SyncError::Retry("等待同步通知连接超时".into()))??;
        let mime = response.headers().get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .and_then(|value| value.split(';').next());
        if !mime.is_some_and(|value| value.trim().eq_ignore_ascii_case("text/event-stream")) {
            return Err(SyncError::Blocked("同步通知响应不是 SSE".into()));
        }
        notify(StreamEvent::Connected);
        let mut frame = SseFrame::default();
        loop {
            let chunk = tokio::time::timeout(SSE_IDLE, response.chunk()).await
                .map_err(|_| SyncError::Retry("同步通知心跳超时".into()))?
                .map_err(network_error)?;
            let Some(chunk) = chunk else { return Ok(()) };
            frame.read(&chunk, notify)?;
        }
    }
}

/// OSS 使用自身的短时签名，禁止把部署凭据带到对象存储。
fn attachment_url(value: &str) -> Result<url::Url, SyncError> {
    let parsed = url::Url::parse(value).map_err(|_| SyncError::Blocked("OSS 地址无效".into()))?;
    if parsed.scheme() != "https" || parsed.host_str().is_none()
        || !parsed.username().is_empty() || parsed.password().is_some() || parsed.fragment().is_some()
    {
        return Err(SyncError::Blocked("OSS 必须使用 HTTPS 签名地址".into()));
    }
    Ok(parsed)
}

/// 按 SSE 帧读取有界业务数据。支持分块、注释心跳、LF、CRLF 和 CR。
#[derive(Default)]
struct SseFrame {
    line: Vec<u8>,
    skip_lf: bool,
    change: bool,
    data: Vec<u8>,
}

impl SseFrame {
    fn read(&mut self, bytes: &[u8], notify: &dyn Fn(StreamEvent)) -> Result<(), SyncError> {
        for &byte in bytes {
            let skip_lf = std::mem::replace(&mut self.skip_lf, byte == b'\r');
            match byte {
                b'\n' if skip_lf => {}
                b'\n' | b'\r' => {
                    if self.line.is_empty() {
                        if self.change && !self.data.is_empty() {
                            let event: ChangeNotification = decode_api_data(&self.data)?;
                            if event.latest_seq <= 0 {
                                return Err(SyncError::Blocked("无效的同步通知序号".into()));
                            }
                            notify(StreamEvent::Changed);
                        }
                        self.change = false;
                        self.data.clear();
                    } else {
                        let line = self.line.strip_prefix(b"\xef\xbb\xbf").unwrap_or(&self.line);
                        if let Some(value) = line.strip_prefix(b"event:") {
                            self.change = value.strip_prefix(b" ").unwrap_or(value) == b"changed";
                        } else if let Some(value) = line.strip_prefix(b"data:") {
                            let value = value.strip_prefix(b" ").unwrap_or(value);
                            if self.data.len() + value.len() + 1 > MAX_SSE_LINE {
                                return Err(SyncError::Blocked("SSE 通知数据过长".into()));
                            }
                            self.data.extend_from_slice(value);
                            self.data.push(b'\n');
                        }
                    }
                    self.line.clear();
                }
                _ if self.line.len() == MAX_SSE_LINE => {
                    return Err(SyncError::Blocked("SSE 通知行过长".into()));
                }
                _ => self.line.push(byte),
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    /// HTTP 成功需要业务码成功及合法数据。错误体原文不进入日志。
    #[test]
    fn api_response_requires_success_code_and_data() {
        let result = decode_api_data::<u64>(br#"{"code":200,"message":"success","data":42,"timestamp":1}"#);
        assert_eq!(result.unwrap(), 42);
        let result = decode_api_data::<u64>(br#"{"code":503,"message":"private","data":null,"timestamp":1}"#);
        assert!(matches!(result, Err(SyncError::Retry(message)) if !message.contains("private")));
        for invalid in [
            br#"{"code":200,"message":"success","data":null,"timestamp":1}"#.as_slice(),
            br#"{"latest_seq":42}"#,
        ] {
            assert!(matches!(decode_api_data::<u64>(invalid), Err(SyncError::Blocked(_))));
        }
    }

    /// 权限拒绝降低重试频率，未知的 403 仍允许重新申请签名。
    #[test]
    fn oss_permission_denial_reports_safe_diagnostics() {
        let mut headers = header::HeaderMap::new();
        headers.insert("x-oss-ec", header::HeaderValue::from_static("0003-00000001"));
        headers.insert("x-oss-request-id", header::HeaderValue::from_static("ABCD1234"));
        let error = oss_error(reqwest::StatusCode::FORBIDDEN, &headers, "上传");
        assert!(matches!(&error, SyncError::Blocked(message)
            if message.contains("0003-00000001") && message.contains("ABCD1234")));

        headers.remove("x-oss-ec");
        headers.insert("x-oss-request-id", header::HeaderValue::from_static("https://example.test/?signature=secret"));
        let error = oss_error(reqwest::StatusCode::FORBIDDEN, &headers, "上传");
        assert!(matches!(error, SyncError::Retry(message) if !message.contains("signature")));
    }

    /// 真实 SSE 字节可以在任意位置分块。心跳和不完整事件都不应触发补拉。
    #[test]
    fn fragmented_sse_dispatches_only_complete_change_events() {
        let count = Cell::new(0);
        let notify = |event| {
            assert!(matches!(event, StreamEvent::Changed));
            count.set(count.get() + 1);
        };
        let mut frame = SseFrame::default();
        for bytes in [
            b"\xef\xbb\xbfeve".as_slice(),
            b"nt: changed\r",
            b"\ndata: {\"code\":200,\"message\":\"success\",\r\ndata: \"data\":{\"latest_seq\":102},\"timestamp\":1}\r",
            b"\n",
        ] {
            frame.read(bytes, &notify).unwrap();
        }
        assert_eq!(count.get(), 0);
        frame.read(b"\r\n: heartbeat\r\n\r\nevent: ignored\ndata: 42\n\n", &notify).unwrap();
        assert_eq!(count.get(), 1);
        frame.read(b"event: changed\rdata: {\"code\":200,\"message\":\"success\",\"data\":{\"latest_seq\":103},\"timestamp\":1}\r\r", &notify).unwrap();
        assert_eq!(count.get(), 2);
        assert!(matches!(frame.read(b"event: changed\ndata: {\"latest_seq\":104}\n\n", &notify),
            Err(SyncError::Blocked(_))));
        assert_eq!(count.get(), 2);
    }

    /// 分页使用 GET，验证真正的 HTTP 请求构造器能序列化 64 位游标。
    #[test]
    fn pull_query_contains_only_cursor_and_limit() {
        let request = PullRequest {
            after: i64::MAX - 1,
            limit: BATCH_LIMIT,
        };
        let http = Client::new();
        let request = http.get("https://sync.test/sync/changes").query(&request).build().unwrap();
        let params: std::collections::HashMap<_, _> = request.url().query_pairs().into_owned().collect();
        assert_eq!(params["after"], (i64::MAX - 1).to_string());
        assert_eq!(params["limit"], "100");
        assert_eq!(params.len(), 2);
    }
}
