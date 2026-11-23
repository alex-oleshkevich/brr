use std::{ffi::OsString, fs, sync::Arc};

use brr_core::{
    ClientId, DisplayEnv, Error, MS_PER_DAY, McpCall, McpCallId, Order, Page, Paths, now_ms,
    settings,
};
use brr_store::{event, mcp_call};
use serde_json::json;
use tempfile::tempdir;

use super::{SweepItem, SweepRule, clear_stale, cutoff_of};

#[test]
fn rules_serialize_as_ui_names() {
    assert_eq!(
        serde_json::to_value(SweepRule::ArtifactsAge).unwrap(),
        "artifacts_age"
    );
    assert_eq!(
        serde_json::to_value(SweepRule::CaptchaSolvesAge).unwrap(),
        "captcha_solves_age"
    );
    assert_eq!(
        serde_json::to_value(SweepRule::McpCallsAge).unwrap(),
        "mcp_calls_age"
    );
}

#[test]
fn cutoff_round_trips_through_the_item_id() {
    let item = SweepItem {
        kind: "events".to_owned(),
        id: "before:1234".to_owned(),
        label: String::new(),
        bytes: 0,
    };

    assert_eq!(cutoff_of(&item).unwrap(), 1234);
}

#[test]
fn clear_stale_removes_only_what_an_earlier_run_left() {
    let dir = tempdir().unwrap();
    let paths = Paths {
        config_dir: dir.path().join("config"),
        data_dir: dir.path().join("data"),
        state_dir: dir.path().join("state"),
        runtime_dir: dir.path().join("run"),
    };
    let scratch = paths.data_dir.join("tmp/export-1");
    let staging = paths.data_dir.join("extensions/01ABC.tmp");
    let installed = paths.data_dir.join("extensions/01ABD/1.0");
    let partial = paths
        .storage_dir()
        .join("artifacts/a/.brr-tmp-f.png.01ABC.tmp");
    let stored = paths.storage_dir().join("artifacts/a/f.png");
    for dir in [&scratch, &staging, &installed] {
        fs::create_dir_all(dir).unwrap();
    }
    fs::create_dir_all(stored.parent().unwrap()).unwrap();
    fs::write(&partial, b"half").unwrap();
    fs::write(&stored, b"whole").unwrap();

    clear_stale(&paths);

    assert!(!scratch.exists() && !staging.exists() && !partial.exists());
    assert!(installed.exists() && stored.exists());
}

const CONFIG_WITH_FILE_VAULT: &str = "[vault]\nkey_source = \"file\"\n";

fn logged(ts: i64) -> McpCall {
    McpCall {
        id: McpCallId::new(),
        ts,
        client_id: ClientId::new(),
        client_label: "agent".to_owned(),
        tool: "tab.navigate".to_owned(),
        args: json!({}),
        ok: true,
        error_code: None,
        error_message: None,
        result: None,
        duration_ms: 1,
    }
}

async fn scratch_app() -> (tempfile::TempDir, Arc<crate::App>) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths {
        config_dir: dir.path().join("config"),
        data_dir: dir.path().join("data"),
        state_dir: dir.path().join("state"),
        runtime_dir: dir.path().join("run").join("brr"),
    };
    fs::create_dir_all(&paths.config_dir).unwrap();
    fs::write(paths.config_file(), CONFIG_WITH_FILE_VAULT).unwrap();
    let (loaded, sources) = settings::load(&paths.config_file(), &[]).unwrap();

    let app = crate::App::start(crate::Boot {
        paths,
        settings: loaded,
        sources,
        env: Vec::new(),
        display_env: DisplayEnv::default(),
        path_env: OsString::new(),
        cft_base_url: String::new(),
        version: "0.0.0-test",
    })
    .await
    .unwrap();

    (dir, app)
}

#[tokio::test]
async fn mcp_calls_age_sweep_deletes_only_old_rows() {
    let (_dir, app) = scratch_app().await;
    let now = now_ms();
    let days = app.settings().retention.mcp_calls_days;
    let cutoff = now - i64::from(days) * MS_PER_DAY;
    let old = logged(cutoff - 1);
    let recent = logged(now);
    let old_id = old.id;
    let recent_id = recent.id;
    app.store
        .run(move |c| -> Result<(), Error> {
            mcp_call::insert(c, &old)?;
            mcp_call::insert(c, &recent)?;
            Ok(())
        })
        .await
        .unwrap();

    let preview = super::sweep_at(&app, now, true).await.unwrap();
    let group = preview
        .groups
        .iter()
        .find(|group| group.rule == SweepRule::McpCallsAge)
        .unwrap();
    assert_eq!(group.items[0].kind, "mcp_calls");
    assert_eq!(group.items[0].id, format!("before:{cutoff}"));
    assert_eq!(
        group.items[0].label,
        format!("1 mcp calls older than {days} days")
    );
    assert!(
        app.store
            .run(move |c| mcp_call::get(c, &old_id))
            .await
            .is_ok()
    );

    super::sweep_at(&app, now, false).await.unwrap();
    assert!(
        app.store
            .run(move |c| mcp_call::get(c, &old_id))
            .await
            .is_err()
    );
    assert!(
        app.store
            .run(move |c| mcp_call::get(c, &recent_id))
            .await
            .is_ok()
    );

    let query = event::Query {
        since: None,
        kinds: vec!["retention.sweep_completed".to_owned()],
        subject: None,
        instance_id: None,
        from_ts: None,
        to_ts: None,
        order: Order::Asc,
        page: Page::new(None, None),
    };
    let events = app
        .store
        .run(move |c| event::list(c, &query))
        .await
        .unwrap()
        .0;
    assert!(
        events
            .iter()
            .any(|event| event.data["deleted"]["mcp_calls"].as_u64() == Some(1)),
        "{events:?}"
    );
}
