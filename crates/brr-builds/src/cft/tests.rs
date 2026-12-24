use axum::{Router, routing::get};
use brr_core::{BuildSource, Error};

use super::resolve;
use crate::{Want, test_support::serve};

const LAST_KNOWN_GOOD: &str =
    include_str!("../../tests/fixtures/last-known-good-versions-with-downloads.json");
const KNOWN_GOOD: &str =
    include_str!("../../tests/fixtures/known-good-versions-with-downloads.json");
const X86_64: &str = "x86_64";
const AARCH64: &str = "aarch64";
const STABLE_VERSION: &str = "157.0.8103.78";
const STABLE_URL: &str = "https://storage.googleapis.com/chrome-for-testing-public/157.0.8103.78/linux64/chrome-linux64.zip";
const HEADLESS_SHELL_URL: &str = "https://storage.googleapis.com/chrome-for-testing-public/157.0.8103.78/linux64/chrome-headless-shell-linux64.zip";

async fn serve_fixtures() -> String {
    serve(
        Router::new()
            .route(
                "/last-known-good-versions-with-downloads.json",
                get(|| async { LAST_KNOWN_GOOD }),
            )
            .route(
                "/known-good-versions-with-downloads.json",
                get(|| async { KNOWN_GOOD }),
            ),
    )
    .await
}

fn is_build_missing(result: Result<impl std::fmt::Debug, Error>) -> String {
    match result {
        Err(Error::BuildMissing { reason }) => reason,
        other => panic!("expected BuildMissing, got {other:?}"),
    }
}

#[tokio::test]
async fn resolves_a_channel() {
    let base = serve_fixtures().await;

    let release = resolve(
        &reqwest::Client::new(),
        &base,
        BuildSource::Cft,
        &Want::Channel("stable".into()),
        X86_64,
    )
    .await
    .unwrap();

    assert_eq!(release.version, STABLE_VERSION);
    assert_eq!(release.url, STABLE_URL);
    assert_eq!(release.channel.as_deref(), Some("stable"));
}

#[tokio::test]
async fn unknown_channel_and_version_are_build_missing() {
    let base = serve_fixtures().await;
    let http = reqwest::Client::new();

    let channel = is_build_missing(
        resolve(
            &http,
            &base,
            BuildSource::Cft,
            &Want::Channel("nightly".into()),
            X86_64,
        )
        .await,
    );
    let version = is_build_missing(
        resolve(
            &http,
            &base,
            BuildSource::Cft,
            &Want::Version("1.2.3.4".into()),
            X86_64,
        )
        .await,
    );

    assert!(channel.contains("nightly"));
    assert!(version.contains("1.2.3.4"));
}

#[tokio::test]
async fn arm64_picks_the_arm_download() {
    let base = serve_fixtures().await;

    let release = resolve(
        &reqwest::Client::new(),
        &base,
        BuildSource::Cft,
        &Want::Channel("stable".into()),
        AARCH64,
    )
    .await
    .unwrap();

    assert_eq!(release.version, STABLE_VERSION);
    assert!(release.url.contains("linux-arm64/chrome-linux-arm64.zip"));
}

#[tokio::test]
async fn headless_shell_resolves_its_own_download() {
    let base = serve_fixtures().await;

    let release = resolve(
        &reqwest::Client::new(),
        &base,
        BuildSource::HeadlessShell,
        &Want::Channel("stable".into()),
        X86_64,
    )
    .await
    .unwrap();

    assert_eq!(release.source, BuildSource::HeadlessShell);
    assert_eq!(release.version, STABLE_VERSION);
    assert_eq!(release.url, HEADLESS_SHELL_URL);
}
