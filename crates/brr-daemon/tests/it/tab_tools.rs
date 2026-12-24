#![allow(clippy::unwrap_used, clippy::disallowed_macros)]

use crate::common;

use std::sync::Arc;

use brr_core::{
    ArtifactKind, Capability, ClientKind, Error, IdleOverrides, Instance, InstanceId, Tab,
};
use brr_daemon::{App, CallClient, ops};
use brr_store::{artifact, build};
use serde_json::{Value, json};
use tokio::time;

use common::{KillOnDrop, add_profile, chrome_app, ctx, listen, settled};

const BUTTON_PAGE: &str = "data:text/html,<button onclick=\"document.title='x'\">b</button>";
const OTHER_PAGE: &str = "data:text/html,<p>other</p>";
const ARTICLE_PAGE: &str = "data:text/html,<html><head><title>T</title></head><body><article><h1>Heading</h1><p>First paragraph of the article, long enough to read as content for the extractor.</p><p>Second paragraph of the article with more words so the extractor keeps it.</p></article></body></html>";
const DIALOG_PAGE: &str = "data:text/html,<button onclick=\"alert(1)\">b</button>";
const REF_MARK: &str = "[ref=";
const DIALOG_BUDGET: std::time::Duration = std::time::Duration::from_secs(10);
const PNG_BASE64_PREFIX: &str = "iVBORw0KGgo";
const PDF_MAGIC: &[u8] = b"%PDF-";
const PROFILE: &str = "p";

async fn call(
    app: &Arc<App>,
    client: &CallClient,
    name: &str,
    input: Value,
) -> Result<Value, Error> {
    let mut context = ctx(app);
    context.client = client.clone();

    ops::dispatch(context, ops::find(name).unwrap(), input).await
}

async fn rest_client(app: &Arc<App>, label: &str) -> CallClient {
    let created = app
        .clients
        .create(app, ClientKind::Rest, label.to_string())
        .await
        .unwrap();

    app.clients.resolve(app, &created.id).await.unwrap()
}

// A scratch app whose Build lists `capabilities`, with one ephemeral Profile `p`.
async fn app_with(
    capabilities: Vec<Capability>,
) -> Option<(tempfile::TempDir, Arc<App>, KillOnDrop)> {
    let (dir, app, build_id) = chrome_app(&[]).await?;
    app.store
        .run(move |c| {
            let mut found = build::get(c, &build_id)?;
            found.capabilities = capabilities;

            build::update(c, &found)
        })
        .await
        .unwrap();
    add_profile(&app, build_id, PROFILE, false, IdleOverrides::default()).await;
    let browsers = KillOnDrop::new(&app, Vec::new());

    Some((dir, app, browsers))
}

async fn launch(
    app: &Arc<App>,
    browsers: &KillOnDrop,
    client: &CallClient,
    url: &str,
) -> (InstanceId, Tab) {
    let launched = call(
        app,
        client,
        "instance.launch",
        json!({"profile": PROFILE, "url": url}),
    )
    .await
    .unwrap();
    let instance: Instance = serde_json::from_value(launched["instance"].clone()).unwrap();
    browsers.track(instance.id);

    (
        instance.id,
        serde_json::from_value(launched["tab"].clone()).unwrap(),
    )
}

async fn stop(app: &Arc<App>, client: &CallClient, instance_id: InstanceId) {
    call(
        app,
        client,
        "instance.stop",
        json!({"instance_id": instance_id}),
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn lease_rules_on_tools() {
    let Some((_dir, app, browsers)) = app_with(Vec::new()).await else {
        return;
    };
    let (a, b) = (rest_client(&app, "a").await, rest_client(&app, "b").await);
    let (instance_id, tab) = launch(&app, &browsers, &a, BUTTON_PAGE).await;
    let leases_before = app.leases.list(None, None).await;

    let blocked = call(
        &app,
        &b,
        "tab.click",
        json!({"tab_id": tab.id, "selector": "button"}),
    )
    .await;
    assert_eq!(
        blocked,
        Err(Error::LeaseHeld {
            client_id: a.client_id.clone()
        })
    );
    let shot = call(&app, &b, "tab.screenshot", json!({"tab_id": tab.id}))
        .await
        .unwrap();
    assert!(shot["inline_base64"].is_string());
    call(&app, &b, "tab.snapshot", json!({"tab_id": tab.id}))
        .await
        .unwrap();
    assert_eq!(app.leases.list(None, None).await, leases_before);

    call(
        &app,
        &a,
        "tab.click",
        json!({"tab_id": tab.id, "selector": "button"}),
    )
    .await
    .unwrap();
    settled(async || {
        let got = call(&app, &a, "tab.get", json!({"tab_id": tab.id}))
            .await
            .unwrap();

        got["title"] == "x"
    })
    .await;

    stop(&app, &a, instance_id).await;
}

#[tokio::test]
async fn refs_and_args() {
    let Some((_dir, app, browsers)) = app_with(Vec::new()).await else {
        return;
    };
    let a = rest_client(&app, "a").await;
    let (instance_id, tab) = launch(&app, &browsers, &a, BUTTON_PAGE).await;

    let snapshot = call(&app, &a, "tab.snapshot", json!({"tab_id": tab.id}))
        .await
        .unwrap();
    let text = snapshot["snapshot"].as_str().unwrap();
    let button_ref = text
        .lines()
        .find(|line| line.contains("button"))
        .and_then(|line| line.split(REF_MARK).nth(1))
        .and_then(|rest| rest.split(']').next())
        .unwrap()
        .to_owned();

    call(
        &app,
        &a,
        "tab.click",
        json!({"tab_id": tab.id, "ref": button_ref}),
    )
    .await
    .unwrap();

    call(
        &app,
        &a,
        "tab.navigate",
        json!({"tab_id": tab.id, "url": OTHER_PAGE}),
    )
    .await
    .unwrap();
    let stale = call(
        &app,
        &a,
        "tab.click",
        json!({"tab_id": tab.id, "ref": button_ref}),
    )
    .await;
    assert_eq!(stale, Err(Error::StaleRef));

    let both = call(
        &app,
        &a,
        "tab.click",
        json!({"tab_id": tab.id, "ref": button_ref, "selector": "button"}),
    )
    .await;
    assert!(matches!(
        both,
        Err(Error::InvalidArgument { field, .. }) if field == "ref"
    ));

    stop(&app, &a, instance_id).await;
}

#[tokio::test]
async fn capture_and_artifacts() {
    let capabilities = vec![Capability::Pdf, Capability::Har];
    let Some((_dir, app, browsers)) = app_with(capabilities).await else {
        return;
    };
    let addr = listen(&app).await;
    let a = rest_client(&app, "a").await;
    let (instance_id, tab) = launch(&app, &browsers, &a, BUTTON_PAGE).await;

    let shot = call(
        &app,
        &a,
        "tab.screenshot",
        json!({"tab_id": tab.id, "full_page": true}),
    )
    .await
    .unwrap();
    assert!(
        shot["inline_base64"]
            .as_str()
            .unwrap()
            .starts_with(PNG_BASE64_PREFIX)
    );
    assert!(shot["artifact_id"].is_null());

    let pdf = call(
        &app,
        &a,
        "tab.pdf",
        json!({"tab_id": tab.id, "return": "url"}),
    )
    .await
    .unwrap();
    assert!(pdf["artifact_id"].is_string());
    let url = pdf["url"].as_str().unwrap();
    let path = &url[url.find("/v1/").unwrap()..];
    let served = reqwest::get(format!("http://{addr}{path}"))
        .await
        .unwrap()
        .bytes()
        .await
        .unwrap();
    assert!(served.starts_with(PDF_MAGIC));

    call(&app, &a, "tab.har_start", json!({"tab_id": tab.id}))
        .await
        .unwrap();
    call(
        &app,
        &a,
        "tab.navigate",
        json!({"tab_id": tab.id, "url": OTHER_PAGE}),
    )
    .await
    .unwrap();
    let har = call(&app, &a, "tab.har_stop", json!({"tab_id": tab.id}))
        .await
        .unwrap();
    let har_id = serde_json::from_value(har["artifact_id"].clone()).unwrap();
    let stored = app
        .store
        .run(move |c| artifact::get(c, &har_id))
        .await
        .unwrap();
    assert_eq!(stored.kind, ArtifactKind::Har);

    call(
        &app,
        &a,
        "tab.navigate",
        json!({"tab_id": tab.id, "url": ARTICLE_PAGE}),
    )
    .await
    .unwrap();
    let markdown = call(&app, &a, "tab.get_markdown", json!({"tab_id": tab.id}))
        .await
        .unwrap();
    assert!(markdown["content"].as_str().unwrap().starts_with("# "));

    stop(&app, &a, instance_id).await;
}

#[tokio::test]
async fn capability_gate() {
    let Some((_dir, app, browsers)) = app_with(Vec::new()).await else {
        return;
    };
    let a = rest_client(&app, "a").await;
    let (instance_id, tab) = launch(&app, &browsers, &a, BUTTON_PAGE).await;
    let b = rest_client(&app, "b").await;
    let leases_before = app.leases.list(None, None).await;

    let gated = call(&app, &b, "tab.pdf", json!({"tab_id": tab.id})).await;
    assert_eq!(
        gated,
        Err(Error::EngineUnsupported {
            capability: Capability::Pdf
        })
    );
    let gated = call(&app, &b, "tab.har_start", json!({"tab_id": tab.id})).await;
    assert_eq!(
        gated,
        Err(Error::EngineUnsupported {
            capability: Capability::Har
        })
    );
    assert_eq!(app.leases.list(None, None).await, leases_before);

    stop(&app, &a, instance_id).await;
}

#[tokio::test]
async fn a_dialog_does_not_stall_the_tool_that_opened_it() {
    let Some((_dir, app, browsers)) = app_with(Vec::new()).await else {
        return;
    };
    let a = rest_client(&app, "a").await;
    let (instance_id, tab) = launch(&app, &browsers, &a, DIALOG_PAGE).await;

    let clicked = time::timeout(
        DIALOG_BUDGET,
        call(
            &app,
            &a,
            "tab.click",
            json!({"tab_id": tab.id, "selector": "button"}),
        ),
    )
    .await
    .unwrap();
    clicked.unwrap();

    call(
        &app,
        &a,
        "tab.handle_dialog",
        json!({"tab_id": tab.id, "accept": true}),
    )
    .await
    .unwrap();

    stop(&app, &a, instance_id).await;
}

#[tokio::test]
async fn only_the_lease_holder_snapshot_assigns_refs() {
    let Some((_dir, app, browsers)) = app_with(Vec::new()).await else {
        return;
    };
    let (a, b) = (rest_client(&app, "a").await, rest_client(&app, "b").await);
    let (instance_id, tab) = launch(&app, &browsers, &a, BUTTON_PAGE).await;

    let mine = call(&app, &a, "tab.snapshot", json!({"tab_id": tab.id}))
        .await
        .unwrap();
    let mine = mine["snapshot"].as_str().unwrap();
    assert!(mine.contains(REF_MARK));
    let button_ref = mine
        .lines()
        .find(|line| line.contains("button"))
        .and_then(|line| line.split(REF_MARK).nth(1))
        .and_then(|rest| rest.split(']').next())
        .unwrap()
        .to_owned();

    let theirs = call(&app, &b, "tab.snapshot", json!({"tab_id": tab.id}))
        .await
        .unwrap();
    let theirs = theirs["snapshot"].as_str().unwrap();
    assert!(theirs.contains("button"));
    assert!(!theirs.contains(REF_MARK));

    call(
        &app,
        &a,
        "tab.click",
        json!({"tab_id": tab.id, "ref": button_ref}),
    )
    .await
    .unwrap();

    stop(&app, &a, instance_id).await;
}
