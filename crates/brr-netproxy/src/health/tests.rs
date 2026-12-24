use brr_core::ProxyScheme;

use super::check;
use crate::support::{self, PASSWORD};

#[tokio::test]
async fn healthy_through_http_and_socks5_upstreams() {
    let (origin, _) = support::origin("ip=203.0.113.9\nloc=DE\n").await;
    let (http, _) = support::http_proxy().await;
    let (socks, _) = support::socks5_proxy().await;
    let url = format!("http://{origin}/cdn-cgi/trace");

    for (scheme, addr) in [(ProxyScheme::Http, http), (ProxyScheme::Socks5, socks)] {
        let health = check(support::upstream(scheme, addr, PASSWORD), &url)
            .await
            .unwrap();

        assert_eq!(health.exit_ip, "203.0.113.9");
        assert_eq!(health.country.as_deref(), Some("DE"));
        assert!(health.latency_ms > 0);
    }
}

#[tokio::test]
async fn unhealthy_when_upstream_refuses_or_rejects() {
    let (origin, _) = support::origin("ip=203.0.113.9\n").await;
    let (http, _) = support::http_proxy().await;
    let (socks, _) = support::socks5_proxy().await;
    let closed = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .unwrap()
        .local_addr()
        .unwrap();
    let url = format!("http://{origin}/");

    for (scheme, addr, password) in [
        (ProxyScheme::Http, closed, PASSWORD),
        (ProxyScheme::Http, http, "wrong"),
        (ProxyScheme::Socks5, socks, "wrong"),
    ] {
        let result = check(support::upstream(scheme, addr, password), &url).await;

        assert!(!result.unwrap_err().is_empty());
    }
}
