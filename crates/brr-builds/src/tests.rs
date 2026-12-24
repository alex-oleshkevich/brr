use axum::{Router, routing::get};
use brr_core::{BuildSource, Error};
use tokio::sync::mpsc;

use crate::{Release, fetch_json, install, read_capped, test_support::serve};

const UNREACHABLE: &str = "http://127.0.0.1:1";
const BIG_BODY: &str = r#"{"padding":"0123456789"}"#;

#[tokio::test]
async fn install_rejects_a_version_that_is_not_dotted_digits() {
    let builds = tempfile::tempdir().unwrap();
    let (sender, _receiver) = mpsc::channel(1);

    for version in ["", "..", "1.2/../3", "1..2", "abc"] {
        let release = Release {
            source: BuildSource::Cft,
            version: version.into(),
            channel: None,
            url: format!("{UNREACHABLE}/x.zip"),
            sha256: None,
        };

        let result = install(
            &reqwest::Client::new(),
            &release,
            builds.path(),
            sender.clone(),
        )
        .await;

        let Err(Error::BuildMissing { reason }) = result else {
            panic!("expected BuildMissing for {version:?}");
        };
        assert!(reason.contains("not a browser version"), "{version}");
    }
}

#[tokio::test]
async fn json_body_is_capped() {
    let base = serve(Router::new().route("/big", get(|| async { BIG_BODY }))).await;
    let url = format!("{base}/big");
    let http = reqwest::Client::new();

    let capped = read_capped(
        http.get(&url).send().await.unwrap(),
        BIG_BODY.len() - 1,
        "t",
    )
    .await;
    let exact = read_capped(http.get(&url).send().await.unwrap(), BIG_BODY.len(), "t").await;

    assert!(capped.is_err());
    assert_eq!(exact.unwrap().len(), BIG_BODY.len());
    assert!(
        fetch_json::<serde_json::Value>(http.get(&url), &url)
            .await
            .is_ok()
    );
}
