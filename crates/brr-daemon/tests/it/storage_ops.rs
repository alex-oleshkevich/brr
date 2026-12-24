#![allow(clippy::unwrap_used, clippy::disallowed_macros)]

use crate::common;

use std::sync::Arc;

use brr_core::{ArtifactKind, capture::ReturnMode};
use brr_daemon::{
    App, ops,
    services::artifacts::{self, ArtifactOwner},
};
use serde_json::{Value, json};

use common::{ctx, listen, scratch_app};

const MIB: usize = 1024 * 1024;
const WRONG_SECRET: &str = "s3cr3t-XYZ";

struct S3Env {
    endpoint: String,
    key: String,
    secret: String,
    bucket: String,
}

fn s3_env() -> Option<S3Env> {
    let get = |name: &str| std::env::var(name).ok().filter(|value| !value.is_empty());
    let found = (|| {
        Some(S3Env {
            endpoint: get("BRR_TEST_S3_ENDPOINT")?,
            key: get("BRR_TEST_S3_KEY")?,
            secret: get("BRR_TEST_S3_SECRET")?,
            bucket: get("BRR_TEST_S3_BUCKET")?,
        })
    })();
    if found.is_none() {
        eprintln!(
            "skipped: set BRR_TEST_S3_ENDPOINT, _KEY, _SECRET and _BUCKET to run the live S3 tests"
        );
    }

    found
}

async fn call(app: &Arc<App>, name: &str, input: Value) -> Value {
    ops::dispatch(ctx(app), ops::find(name).unwrap(), input)
        .await
        .unwrap()
}

#[tokio::test]
async fn backend_set_and_presign() {
    let Some(env) = s3_env() else { return };
    let (_dir, app) = scratch_app().await;
    let addr = listen(&app).await;
    let http = reqwest::Client::new();
    let put = |secret: &str| {
        http.put(format!("http://{addr}/v1/storage/backend"))
            .json(&json!({
                "backend": "s3",
                "endpoint": env.endpoint,
                "region": "us-east-1",
                "bucket": env.bucket,
                "access_key_id": env.key,
                "path_style": true,
                "secret_access_key": secret,
            }))
    };
    let before = app.settings().storage.clone();

    let wrong = put(WRONG_SECRET).send().await.unwrap();
    assert_eq!(wrong.status(), 503);
    let body = wrong.text().await.unwrap();
    assert!(body.contains("StorageUnavailable"), "{body}");
    assert!(!body.contains(WRONG_SECRET), "{body}");
    assert_eq!(app.settings().storage, before);

    let right = put(&env.secret).send().await.unwrap();
    assert_eq!(right.status(), 200, "{:?}", right.text().await);
    let shown = call(&app, "storage.backend_get", json!({})).await;
    assert_eq!(shown["backend"], "s3");
    assert_eq!(shown["secret_access_key"]["set"], true);
    let tail = &env.secret[env.secret.len() - 4..];
    assert_eq!(shown["secret_access_key"]["hint"], format!("…{tail}"));
    assert!(shown["error"].is_null());
    assert!(!shown.to_string().contains(&env.secret));

    let tested = call(
        &app,
        "storage.backend_test",
        json!({"backend": "s3", "endpoint": env.endpoint, "bucket": env.bucket,
               "access_key_id": env.key, "path_style": true}),
    )
    .await;
    assert_eq!(tested["ok"], true);

    let data = vec![9; 6 * MIB];
    let delivery = artifacts::deliver(
        &app,
        ArtifactKind::Pdf,
        ArtifactOwner::default(),
        "big.pdf",
        "application/pdf",
        data.clone(),
        ReturnMode::Auto,
    )
    .await
    .unwrap();
    let url = delivery.url.unwrap();
    assert!(!url.contains("/v1/a/"), "{url}");
    let fetched = reqwest::get(&url).await.unwrap();
    assert_eq!(fetched.status(), 200);
    assert_eq!(fetched.bytes().await.unwrap().as_ref(), data.as_slice());

    let artifact_id = delivery.artifact_id.unwrap();
    call(&app, "artifact.delete", json!({"artifact_id": artifact_id})).await;
}
