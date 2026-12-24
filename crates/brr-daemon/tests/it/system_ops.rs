#![allow(clippy::unwrap_used)]

use crate::common;

use std::{os::unix::fs::PermissionsExt, sync::Arc};

use brr_core::{ConflictReason, Error, EventData, KeySource, ProfileId, settings};
use brr_daemon::{App, ops, services::backups::PASSPHRASE_SECRET};
use serde_json::{Value, json};

use common::{boot, ctx, paths, scratch_app};

const WATCH_TIMEOUT_MS: u64 = 2000;
const THEME_KEY: &str = "ui.theme";
const PRIVATE_DIR_MODE: u32 = 0o700;
const OPEN_DIR_MODE: u32 = 0o755;

async fn call(app: &Arc<App>, name: &str, input: Value) -> Result<Value, Error> {
    let op = ops::find(name).unwrap();

    ops::dispatch(ctx(app), op, input).await
}

fn profile_created() -> EventData {
    EventData::ProfileCreated {
        profile_id: ProfileId::new(),
        name: "work".to_string(),
    }
}

#[tokio::test(start_paused = true)]
async fn events_watch_returns_the_next_event() {
    let (_dir, app) = scratch_app().await;

    let watching = {
        let app = Arc::clone(&app);
        tokio::spawn(async move {
            call(
                &app,
                "events.watch",
                json!({"timeout_ms": WATCH_TIMEOUT_MS}),
            )
            .await
        })
    };
    // One yield runs the watcher up to its first real await, which is after it subscribed.
    tokio::task::yield_now().await;
    let published = app.events.publish(profile_created()).await.unwrap();

    let result = watching.await.unwrap().unwrap();

    assert_eq!(result["events"][0]["seq"], published.event.seq);
    assert_eq!(result["events"][0]["kind"], "profile.created");
    assert_eq!(result["next_since"], published.event.seq);
}

#[tokio::test]
async fn settings_set() {
    let (dir, app) = scratch_app().await;

    let set = call(
        &app,
        "settings.set",
        json!({THEME_KEY: "dark", "server.bind": "127.0.0.1:9999"}),
    )
    .await
    .unwrap();
    let got = call(&app, "settings.get", json!({})).await.unwrap();

    assert_eq!(set["restart_required"], json!(["server.bind"]));
    assert_eq!(got["restart_pending"], json!(["server.bind"]));
    assert_eq!(got["restart_required"].as_array().unwrap().len(), 4);
    assert_eq!(got["settings"]["ui"]["theme"], "dark");
    assert_eq!(got["sources"][THEME_KEY], "file");
    assert_eq!(got["sources"]["limits.mode"], "default");
    let config = std::fs::read_to_string(paths(dir.path()).config_file()).unwrap();
    assert!(config.contains("theme = \"dark\""));

    let changed = call(&app, "events.list", json!({"kinds": "settings.changed"}))
        .await
        .unwrap();
    assert_eq!(
        changed["events"][0]["data"]["keys"],
        json!(["server.bind", THEME_KEY])
    );
}

#[tokio::test]
async fn a_rejected_patch_does_not_replace_the_backup_passphrase() {
    let (_dir, app) = scratch_app().await;
    let status = async || {
        let got = call(&app, "settings.get", json!({})).await.unwrap();

        got["secrets"][PASSPHRASE_SECRET].clone()
    };
    let before = status().await;

    let rejected = call(
        &app,
        "settings.set",
        json!({PASSPHRASE_SECRET: "new-secret", "idle.tab_min": 0}),
    )
    .await;
    assert!(matches!(rejected, Err(Error::InvalidArgument { .. })));
    assert_eq!(status().await, before);

    call(
        &app,
        "settings.set",
        json!({PASSPHRASE_SECRET: "new-secret"}),
    )
    .await
    .unwrap();
    assert_ne!(status().await, before);
}

#[tokio::test]
async fn startup_guards() {
    let (dir, app) = scratch_app().await;
    let key_file = paths(dir.path()).vault_key_file();

    let second = App::start(boot(dir.path(), &[])).await.err().unwrap();
    assert_eq!(
        second,
        Error::Conflict {
            reason: ConflictReason::DaemonRunning,
            detail: None
        }
    );

    // Another runtime dir (a shell without XDG_RUNTIME_DIR) must not allow a second daemon on the data.
    let mut elsewhere = boot(dir.path(), &[]);
    elsewhere.paths.runtime_dir = dir.path().join("other-run").join("brr");
    let third = App::start(elsewhere).await.err().unwrap();
    assert!(
        matches!(
            third,
            Error::Conflict {
                reason: ConflictReason::DaemonRunning,
                ..
            }
        ),
        "{third:?}"
    );

    drop(app);
    std::fs::remove_file(&key_file).unwrap();

    let restarted = App::start(boot(dir.path(), &[])).await.err().unwrap();
    assert!(
        matches!(restarted, Error::DependencyMissing { .. }),
        "{restarted:?}"
    );
    assert!(!key_file.exists(), "a new key must never be created");
}

#[tokio::test]
async fn runtime_dir_must_be_private() {
    let dir = tempfile::tempdir().unwrap();
    let runtime_dir = paths(dir.path()).runtime_dir;
    std::fs::create_dir_all(&runtime_dir).unwrap();
    std::fs::set_permissions(&runtime_dir, std::fs::Permissions::from_mode(OPEN_DIR_MODE)).unwrap();

    let error = App::start(boot(dir.path(), &[])).await.err().unwrap();

    assert!(matches!(error, Error::Internal { .. }), "{error:?}");
    std::fs::set_permissions(
        &runtime_dir,
        std::fs::Permissions::from_mode(PRIVATE_DIR_MODE),
    )
    .unwrap();
    assert!(App::start(boot(dir.path(), &[])).await.is_ok());
}

#[tokio::test]
async fn runtime_dir_symlink_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let runtime_dir = paths(dir.path()).runtime_dir;
    let target = dir.path().join("elsewhere");
    std::fs::create_dir_all(&target).unwrap();
    std::fs::set_permissions(&target, std::fs::Permissions::from_mode(PRIVATE_DIR_MODE)).unwrap();
    std::fs::create_dir_all(runtime_dir.parent().unwrap()).unwrap();
    std::os::unix::fs::symlink(&target, &runtime_dir).unwrap();

    let error = App::start(boot(dir.path(), &[])).await.err().unwrap();

    assert!(matches!(error, Error::Internal { .. }), "{error:?}");
}

#[tokio::test]
async fn fresh_vault_pins_the_default_key_source() {
    let dir = tempfile::tempdir().unwrap();
    let mut first = boot(dir.path(), &[]);
    std::fs::write(first.paths.config_file(), "").unwrap();
    (first.settings, first.sources) = settings::load(&first.paths.config_file(), &[]).unwrap();
    assert_eq!(first.settings.vault.key_source, None);

    let app = App::start(first).await.unwrap();
    let config = std::fs::read_to_string(paths(dir.path()).config_file()).unwrap();
    assert!(config.contains("key_source = \"file\""), "{config}");
    assert_eq!(app.settings().vault.key_source, Some(KeySource::File));
    drop(app);

    let mut second = boot(dir.path(), &[]);
    (second.settings, second.sources) = settings::load(&second.paths.config_file(), &[]).unwrap();
    assert!(App::start(second).await.is_ok());
}
