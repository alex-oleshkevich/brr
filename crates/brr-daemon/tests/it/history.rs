#![allow(clippy::unwrap_used, clippy::disallowed_macros)]

use crate::common;

use std::{path::Path, sync::Arc};

use brr_core::{
    BuildChoice, Display, EndReason, Error, InstanceState, ProfileKind, ProfileSettings,
};
use brr_daemon::{App, ops};
use brr_store::instance;
use serde_json::{Value, json};

use common::{ctx, instance_row, register_build, scratch_app};

const NO_BROWSER: &str = "/nonexistent/chrome";
const TEMPLATE: &str = "history";
const PROFILE: &str = "remembered";
const EDITED_LOCALE: &str = "de-DE";
const TEMPLATE_ID: &str = "01JD0000000000000000000000";
const ENDED_STOPPED_AT: i64 = 2_000;
const ENDED_FAILED_AT: i64 = 3_000;
const QUEUED_RUNNING_AT: i64 = 4_000;

async fn call(app: &Arc<App>, name: &str, input: Value) -> Result<Value, Error> {
    ops::dispatch(ctx(app), ops::find(name).unwrap(), input).await
}

#[tokio::test]
async fn launch_keeps_what_it_ran_with_after_a_profile_edit() {
    let (_dir, app) = scratch_app().await;
    let build_id = register_build(&app, Path::new(NO_BROWSER)).await;
    let settings = ProfileSettings {
        build: BuildChoice::BuildId(build_id),
        display: Display::Headless,
        ..ProfileSettings::default()
    };
    let template = call(
        &app,
        "template.create",
        json!({"name": TEMPLATE, "settings": &settings}),
    )
    .await
    .unwrap();
    call(
        &app,
        "profile.create",
        json!({"name": PROFILE, "template": TEMPLATE, "kind": ProfileKind::Ephemeral}),
    )
    .await
    .unwrap();

    let launched = call(&app, "instance.launch", json!({"profile": PROFILE})).await;
    let mut edited = settings.clone();
    edited.locale = Some(EDITED_LOCALE.to_owned());
    call(
        &app,
        "profile.update",
        json!({"profile": PROFILE, "settings": edited}),
    )
    .await
    .unwrap();
    let listed = call(&app, "instance.list", json!({"profile": PROFILE}))
        .await
        .unwrap();
    let ran = call(
        &app,
        "instance.get",
        json!({"instance_id": listed["instances"][0]["id"]}),
    )
    .await
    .unwrap();

    assert!(launched.is_err(), "{launched:?}");
    assert_eq!(ran["settings"], serde_json::to_value(&settings).unwrap());
    assert_eq!(ran["template_id"], template["id"]);
    assert_eq!(ran["template_name"], TEMPLATE);
    assert_eq!(ran["extensions"], json!([]));
    assert_eq!(ran["proxy_id"], Value::Null);
}

async fn add_runs(app: &Arc<App>) {
    let mut stopped = instance_row(InstanceState::Stopped, None);
    stopped.profile_name = Some("stopped".to_owned());
    stopped.template_id = Some(TEMPLATE_ID.parse().unwrap());
    stopped.template_name = Some(TEMPLATE.to_owned());
    stopped.end_reason = Some(EndReason::Stop);
    stopped.ended_at = Some(ENDED_STOPPED_AT);

    let mut failed = instance_row(InstanceState::Failed, None);
    failed.profile_name = Some("failed".to_owned());
    failed.end_reason = Some(EndReason::LaunchError);
    failed.ended_at = Some(ENDED_FAILED_AT);

    let mut running = instance_row(InstanceState::Running, None);
    running.profile_name = Some("running".to_owned());
    running.template_id = Some(TEMPLATE_ID.parse().unwrap());
    running.template_name = Some(TEMPLATE.to_owned());
    running.queued_at = QUEUED_RUNNING_AT;

    app.store
        .run(move |c| {
            [stopped, failed, running]
                .iter()
                .try_for_each(|row| instance::insert(c, row))
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn instance_list_pages_with_a_cursor() {
    let (_dir, app) = scratch_app().await;
    add_runs(&app).await;
    let all = call(&app, "instance.list", json!({})).await.unwrap();

    let mut paged = Vec::new();
    let mut cursor = Value::Null;
    loop {
        let page = call(&app, "instance.list", json!({"limit": 1, "cursor": cursor}))
            .await
            .unwrap();
        paged.extend(
            page["instances"]
                .as_array()
                .unwrap()
                .iter()
                .map(|i| i["id"].clone()),
        );
        cursor = page["next_cursor"].clone();
        if cursor.is_null() {
            break;
        }
    }

    let ids: Vec<Value> = all["instances"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| i["id"].clone())
        .collect();
    assert_eq!(ids.len(), 3);
    assert_eq!(paged, ids);
}
