use clip_sync_client::auth::SyncConnection;

#[test]
fn keeps_authorization_within_the_configured_deployment() {
    let connection = SyncConnection::new("https://sync.test/base", "secret").unwrap();
    for path in ["https://elsewhere.test", "//elsewhere.test", "../escape", "%2e%2e/escape", "https:elsewhere.test", "x?token=a", "x#fragment"] {
        assert!(connection.request_url(path).is_err(), "{path}");
    }
}

/// 自建同步接受 HTTP 和 HTTPS，商业认证入口要求 HTTPS。
#[test]
fn self_hosted_connections_accept_http_and_https() {
    for endpoint in ["http://127.0.0.1:8080", "http://localhost:8080", "http://[::1]:8080",
        "http://192.168.1.13:8080", "http://sync.example.test"] {
        assert!(SyncConnection::new(endpoint, "test-token").is_err());
        let connection = SyncConnection::for_self_hosted(endpoint, "test-token").unwrap();
        assert_eq!(connection.request_url("sync/limits").unwrap(), format!("{endpoint}/sync/limits"));
    }
    for endpoint in ["ftp://sync.example.test", "http://user:password@sync.example.test",
        "http://sync.example.test?token=a", "http://sync.example.test#fragment"] {
        assert!(SyncConnection::for_self_hosted(endpoint, "test-token").is_err(), "{endpoint}");
    }
    let connection = SyncConnection::for_self_hosted("https://example.test/base", "test-token").unwrap();
    assert_eq!(connection.request_url("sync/limits").unwrap(), "https://example.test/base/sync/limits");
}
