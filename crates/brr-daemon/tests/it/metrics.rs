#![allow(clippy::unwrap_used)]

use crate::common;

use std::sync::Arc;

use brr_daemon::App;

use common::{listen, scratch_app};

const CONTENT_TYPE_PREFIX: &str = "text/plain; version=0.0.4";

async fn scrape(app: &Arc<App>) -> (reqwest::header::HeaderMap, String) {
    let addr = listen(app).await;
    let response = reqwest::get(format!("http://{addr}/metrics"))
        .await
        .unwrap();
    assert_eq!(response.status(), 200);
    let headers = response.headers().clone();

    (headers, response.text().await.unwrap())
}

#[tokio::test]
async fn metrics_format() {
    let (_dir, app) = scratch_app().await;

    let (headers, body) = scrape(&app).await;

    let content_type = headers["content-type"].to_str().unwrap();
    assert!(
        content_type.starts_with(CONTENT_TYPE_PREFIX),
        "{content_type}"
    );
    assert!(body.contains("brr_admission_queue_depth 0\n"), "{body}");
    for line in body.lines() {
        if line.starts_with('#') {
            continue;
        }
        let (series, value) = line.rsplit_once(' ').unwrap();
        assert!(series.starts_with("brr_"), "{line}");
        assert!(value.parse::<f64>().is_ok(), "{line}");
    }
}
