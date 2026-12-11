use axum::{Router, routing::get};
use brr_core::BuildSource;

use super::{Repo, available, resolve};
use crate::{Available, Want, test_support::serve};

const EDGE_PACKAGES: &str = include_str!("../../tests/fixtures/edge-packages.txt");
const CHROME_PACKAGES: &str = include_str!("../../tests/fixtures/chrome-packages.txt");
const EDGE_PACKAGE: &str = "microsoft-edge-stable";
const CHROME_PACKAGE: &str = "google-chrome-stable";
const AMD64: &str = "amd64";
const ARM64: &str = "arm64";
const EDGE_STABLE_SHA256: &str = "3e53834d9d6e505bc57e6bff44d92cfe8cf0bed9064e88efc5b0d8f1c75f70fa";
const CHROME_VERSION: &str = "159.0.8154.58";
const CHROME_SHA256: &str = "5ab9d93f3a84a2b1d9b5f40ef0561a5f67a242c073988054654f97ba2fa98e9a";

async fn serve_index(arch: &str, body: &'static str) -> String {
    let route = format!("/dists/stable/main/binary-{arch}/Packages");

    serve(Router::new().route(&route, get(move || async move { body }))).await
}

fn edge(url: &str) -> Repo<'_> {
    Repo {
        source: BuildSource::Edge,
        url,
        package: EDGE_PACKAGE,
        arch: AMD64,
    }
}

fn chrome<'a>(url: &'a str, arch: &'a str) -> Repo<'a> {
    Repo {
        source: BuildSource::Chrome,
        url,
        package: CHROME_PACKAGE,
        arch,
    }
}

#[tokio::test]
async fn stable_is_the_highest_version() {
    let url = serve_index(AMD64, EDGE_PACKAGES).await;

    let release = resolve(
        &reqwest::Client::new(),
        &edge(&url),
        &Want::Channel("stable".into()),
    )
    .await
    .unwrap();

    assert_eq!(release.source, BuildSource::Edge);
    assert_eq!(release.version, "142.0.1.2");
    assert_eq!(release.channel.as_deref(), Some("stable"));
    assert_eq!(
        release.url,
        format!(
            "{url}/pool/main/m/microsoft-edge-stable/microsoft-edge-stable_142.0.1.2-1_amd64.deb"
        )
    );
    assert_eq!(release.sha256.as_deref(), Some(EDGE_STABLE_SHA256));
}

#[tokio::test]
async fn a_version_picks_its_stanza() {
    let url = serve_index(AMD64, EDGE_PACKAGES).await;

    let release = resolve(
        &reqwest::Client::new(),
        &edge(&url),
        &Want::Version("141.0.9.9".into()),
    )
    .await
    .unwrap();

    assert_eq!(release.version, "141.0.9.9");
    assert_ne!(release.sha256.as_deref(), Some(EDGE_STABLE_SHA256));
}

#[tokio::test]
async fn available_lists_newest_first() {
    let url = serve_index(AMD64, EDGE_PACKAGES).await;

    let versions = available(&reqwest::Client::new(), &edge(&url))
        .await
        .unwrap();

    assert_eq!(
        versions,
        [
            Available {
                source: BuildSource::Edge,
                channel: Some("stable".into()),
                version: "142.0.1.2".into()
            },
            Available {
                source: BuildSource::Edge,
                channel: None,
                version: "141.0.9.9".into()
            },
        ]
    );
}

#[tokio::test]
async fn chrome_stable_ignores_the_other_packages_of_the_index() {
    let url = serve_index(AMD64, CHROME_PACKAGES).await;

    let release = resolve(
        &reqwest::Client::new(),
        &chrome(&url, AMD64),
        &Want::Channel("stable".into()),
    )
    .await
    .unwrap();

    assert_eq!(release.source, BuildSource::Chrome);
    assert_eq!(release.version, CHROME_VERSION);
    assert_eq!(
        release.url,
        format!(
            "{url}/pool/main/g/google-chrome-stable/google-chrome-stable_{CHROME_VERSION}-1_amd64.deb"
        )
    );
    assert_eq!(release.sha256.as_deref(), Some(CHROME_SHA256));
}

#[tokio::test]
async fn chrome_reads_the_index_of_its_architecture() {
    let url = serve_index(ARM64, CHROME_PACKAGES).await;

    let release = resolve(
        &reqwest::Client::new(),
        &chrome(&url, ARM64),
        &Want::Channel("stable".into()),
    )
    .await
    .unwrap();

    assert_eq!(release.version, CHROME_VERSION);
}
