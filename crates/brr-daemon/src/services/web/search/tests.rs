use axum::{
    Router,
    http::{StatusCode, header::LOCATION},
    routing::get,
};
use brr_core::web::SearchHit;
use test_case::test_case;

use super::{goto_client, resolve, resolve_gotos};

const TARGET: &str = "https://docs.rs/tokio/latest/tokio/macro.select.html";
const RELATIVE: &str = "/somewhere/else";
const UNREACHABLE: &str = "http://127.0.0.1:1/goto?url=x";
const PLAIN_URL: &str = "https://tokio.rs/tokio/tutorial";

async fn serve() -> String {
    let router = Router::new()
        .route(
            "/goto",
            get(|| async { (StatusCode::FOUND, [(LOCATION, TARGET)]) }),
        )
        .route(
            "/relative",
            get(|| async { (StatusCode::FOUND, [(LOCATION, RELATIVE)]) }),
        )
        .route("/page", get(|| async { "a page, not a redirect" }));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move { axum::serve(listener, router).await });

    format!("http://{addr}")
}

#[tokio::test]
async fn redirect_location_is_the_target() {
    let base = serve().await;
    let http = goto_client().unwrap();

    let resolved = resolve(&http, &format!("{base}/goto?url=token")).await;

    assert_eq!(resolved.as_deref(), Some(TARGET));
}

#[test_case("/page"; "no redirect")]
#[test_case("/relative"; "relative location")]
#[tokio::test]
async fn no_target_without_absolute_redirect(path: &str) {
    let base = serve().await;
    let http = goto_client().unwrap();

    assert_eq!(resolve(&http, &format!("{base}{path}")).await, None);
}

#[tokio::test]
async fn unreachable_resolves_to_nothing() {
    let http = goto_client().unwrap();

    assert_eq!(resolve(&http, UNREACHABLE).await, None);
}

#[tokio::test]
async fn plain_hits_stay() {
    let http = goto_client().unwrap();
    let mut hits = vec![SearchHit {
        title: String::new(),
        url: PLAIN_URL.to_owned(),
        snippet: String::new(),
    }];

    resolve_gotos(&http, &mut hits).await;

    assert_eq!(hits[0].url, PLAIN_URL);
}
