#![allow(clippy::unwrap_used)]

use crate::common;

use std::sync::Arc;

use brr_core::{AdmissionMode, Display, Engine, Error, Host, InstanceId, SandboxMode, now_ms};
use brr_daemon::{App, ops, services::admission::AdmitRequest};
use serde_json::{Value, json};
use tokio::sync::watch;

use common::{boot, ctx};

const NAME: &str = "box-1";
// Nothing listens on port 1: the probe fails fast and the Host is still saved.
const UNREACHABLE_URL: &str = "ssh://alex@127.0.0.1:1";
const MAX_INSTANCES: u32 = 2;
const DOCKER_SANDBOX: (&str, &str) = ("BRR_SANDBOX__MODE", "docker");
const ONE_INSTANCE: (&str, &str) = ("BRR_LIMITS__MAX_INSTANCES", "1");

async fn admit(app: &Arc<App>, mode: AdmissionMode) -> Result<Option<Host>, Error> {
    let request = AdmitRequest {
        sandbox: SandboxMode::Docker,
        instance_id: InstanceId::new(),
        profile_name: "placed".to_owned(),
        engine: Engine::Chromium,
        display: Display::Headless,
        tags: Vec::new(),
        priority: 0,
        mode,
        queued_at: now_ms(),
    };

    app.admission
        .admit(app, request, &mut watch::channel(None).1)
        .await
}

async fn call(app: &Arc<App>, name: &str, input: Value) -> Result<Value, Error> {
    let op = ops::find(name).unwrap();

    ops::dispatch(ctx(app), op, input).await
}

async fn create(
    app: &Arc<App>,
    name: &str,
    docker_url: &str,
    max_instances: u32,
) -> Result<Value, Error> {
    call(
        app,
        "host.create",
        json!({ "name": name, "docker_url": docker_url, "max_instances": max_instances }),
    )
    .await
}

// AC-6: the Host that failed its probe takes nothing; local takes what fits, the rest is refused.
#[tokio::test]
async fn unreachable_host_takes_no_launch() {
    let dir = tempfile::tempdir().unwrap();
    let app = App::start(boot(dir.path(), &[DOCKER_SANDBOX, ONE_INSTANCE]))
        .await
        .unwrap();
    create(&app, NAME, UNREACHABLE_URL, MAX_INSTANCES)
        .await
        .unwrap();

    let first = admit(&app, AdmissionMode::Reject).await;
    let second = admit(&app, AdmissionMode::Reject).await;
    let listed = call(&app, "host.list", json!({})).await.unwrap();
    let hosts: Vec<Host> = serde_json::from_value(listed["hosts"].clone()).unwrap();

    assert_eq!(first, Ok(None));
    assert!(matches!(second, Err(Error::CapExceeded { .. })));
    assert!(!hosts[0].status.reachable);
    assert!(hosts[0].status.error.is_some());
}
