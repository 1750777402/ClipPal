//! 同步连接与凭据端口。凭据不能出现在 Debug 或 URL 中。
use async_trait::async_trait;
use url::Url;

#[derive(Clone)]
pub struct SyncConnection {
    endpoint: Url,
    bearer_token: String,
}

impl SyncConnection {
    /// 使用 HTTPS 建立同步连接，供商业认证使用。
    pub fn new(endpoint: &str, bearer_token: &str) -> Result<Self, String> {
        Self::parse(endpoint, bearer_token, false)
    }

    /// 自建同步服务可使用 HTTP 或 HTTPS。请求不会自动跟随重定向。
    pub fn for_self_hosted(endpoint: &str, bearer_token: &str) -> Result<Self, String> {
        Self::parse(endpoint, bearer_token, true)
    }

    /// 两种入口共用凭证、地址和路径校验。
    fn parse(endpoint: &str, bearer_token: &str, allow_http: bool) -> Result<Self, String> {
        let mut endpoint = Url::parse(endpoint).map_err(|_| "同步服务地址无效".to_owned())?;
        match endpoint.scheme() {
            "https" => {}
            "http" if allow_http => {}
            _ if allow_http => return Err("自建同步服务地址必须使用 HTTP 或 HTTPS".into()),
            _ => return Err("同步服务地址必须使用 HTTPS".into()),
        }
        if endpoint.host_str().is_none()
            || !endpoint.username().is_empty() || endpoint.password().is_some()
            || endpoint.query().is_some() || endpoint.fragment().is_some()
        {
            return Err("同步服务地址需要包含主机，且不能包含账号、查询参数或片段".into());
        }
        if bearer_token.is_empty() || !bearer_token.bytes().all(|b| b.is_ascii_graphic()) {
            return Err("同步认证令牌为空或格式无效".into());
        }
        if !endpoint.path().ends_with('/') {
            endpoint.set_path(&format!("{}/", endpoint.path()));
        }
        Ok(Self { endpoint, bearer_token: bearer_token.to_owned() })
    }

    /// 返回规范化部署地址，供本机隔离同步范围，不含认证令牌。
    pub fn endpoint(&self) -> &str { self.endpoint.as_str() }

    pub fn request_url(&self, path: &str) -> Result<String, String> {
        // 只允许客户端内定义的相对端点，防止凭据被发送到其他服务。
        if path.contains(':') || path.starts_with("//")
            || path.contains('\\') || path.split('/').any(|part| part == "..")
            || path.contains('?') || path.contains('#')
        {
            return Err("同步端点路径无效".into());
        }
        let url = self.endpoint.join(path.trim_start_matches('/'))
            .map_err(|_| "同步端点路径无效".to_owned())?;
        if url.origin() != self.endpoint.origin() || !url.path().starts_with(self.endpoint.path()) {
            return Err("同步端点不能离开当前部署地址".into());
        }
        Ok(url.to_string())
    }

    pub fn authorization(&self) -> String { format!("Bearer {}", self.bearer_token) }
}

impl std::fmt::Debug for SyncConnection {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SyncConnection").field("endpoint", &self.endpoint.as_str())
            .field("bearer_token", &"[REDACTED]").finish()
    }
}

#[async_trait]
pub trait SyncAuthProvider: Send + Sync {
    fn is_ready(&self) -> bool;
    async fn connection(&self) -> Result<SyncConnection, String>;
    /// 返回 true 表示凭据已刷新，可以重试一次。部署令牌没有账号刷新流程。
    async fn refresh(&self) -> Result<bool, String> { Ok(false) }
}

pub struct DisabledSyncAuth;
#[async_trait]
impl SyncAuthProvider for DisabledSyncAuth {
    fn is_ready(&self) -> bool { false }
    async fn connection(&self) -> Result<SyncConnection, String> {
        Err("尚未配置同步服务认证".into())
    }
}
