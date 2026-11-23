use std::{ffi::OsString, fs, sync::Arc, time::Duration};

use brr_core::{ClientId, ClientKind, DisplayEnv, Paths, settings};
use brr_store::mcp_call;
use serde_json::{Value, json};
use tempfile::TempDir;
use test_case::test_case;
use tokio::{task, time};

use crate::{App, Boot, CallClient};

use super::{CallRecord, sanitize};

const CONFIG_WITH_FILE_VAULT: &str = "[vault]\nkey_source = \"file\"\n";
const KEEPER: &str = "kept-public";
const FIVE_MB: usize = 5 * 1024 * 1024;
const SETTLE: Duration = Duration::from_secs(5);

#[test_case("tab.cookies_set", true, "[secret]"; "tab cookies set")]
#[test_case("tab.cookies_get", false, "[secret]"; "tab cookies get")]
#[test_case("tab.upload_file", false, "omitted"; "tab upload file")]
#[test_case("artifact.fetch", false, "omitted"; "artifact fetch")]
#[test_case("tab.screenshot", false, "omitted"; "delivery screenshot")]
#[test_case("tab.navigate", false, "MARK-tab.navigate"; "other op keeps text")]
fn marker_never_stored(op: &str, omit_error: bool, expect: &str) {
    let marker = format!("MARK-{op}");
    let (args, result) = fixtures(op, &marker);
    let stored_args = sanitize::args(op, &args);
    let stored_result = sanitize::result(op, &result);
    let dumped = serde_json::to_string(&stored_args).unwrap()
        + &serde_json::to_string(&stored_result).unwrap();

    assert!(dumped.contains(expect), "{op} missing {expect} in {dumped}");
    assert!(
        dumped.contains(KEEPER),
        "{op} dropped a public field: {dumped}"
    );
    if expect != marker {
        assert!(!dumped.contains(&marker), "{op} leaked: {dumped}");
    }
    assert_eq!(sanitize::omits_error(op), omit_error);

    let message = sanitize::error_message(op, &format!("failed {marker}"));
    if omit_error {
        assert!(message.is_none(), "{op} stored an error message");
    } else {
        let url = format!("https://user:{marker}@host/path");
        let message = sanitize::error_message(op, &url).unwrap();
        assert!(!message.contains(&marker), "{op} error leaked: {message}");
        assert!(message.contains("[secret]"));
    }
}

#[test]
fn batch_steps_use_the_step_tool_rule() {
    let password = "MARK-batch-password";
    let cookie = "MARK-batch-cookie";
    let userinfo = "MARK-batch-userinfo";
    let args = json!({
        "continue_on_error": false,
        "steps": [
            {
                "tool": "cookies_set",
                "args": {"cookies": [{"name": "a", "value": password}], "tab_id": KEEPER}
            },
            {
                "tool": "cookies_set",
                "args": {"cookies": [{"name": "b", "value": password}], "tab_id": KEEPER}
            },
            {
                "tool": "navigate",
                "args": {"url": format!("https://user:{userinfo}@host/path")}
            },
            {
                "tool": "no_such_tool",
                "args": {"url": format!("https://user:{userinfo}@other/")}
            }
        ]
    });
    let result = json!({
        "results": [
            {
                "step": 0,
                "tool": "cookies_get",
                "ok": true,
                "output": {"cookies": [{"name": "a", "value": cookie}]},
                "error": null
            },
            {
                "step": 1,
                "tool": "cookies_set",
                "ok": false,
                "output": null,
                "error": {"code": "InvalidArgument", "message": format!("bad {password}")}
            },
            {
                "step": 2,
                "tool": "navigate",
                "ok": false,
                "output": null,
                "error": {"code": "NavigationFailed", "message": format!("https://user:{userinfo}@host/")}
            },
            {
                "step": 3,
                "tool": "screenshot",
                "ok": true,
                "output": {"mime": "image/png", "url": KEEPER, "inline_base64": cookie},
                "error": null
            }
        ]
    });

    let dumped = serde_json::to_string(&sanitize::args("batch.run", &args)).unwrap()
        + &serde_json::to_string(&sanitize::result("batch.run", &result)).unwrap();

    assert!(!dumped.contains(password), "{dumped}");
    assert!(!dumped.contains(cookie), "{dumped}");
    assert!(!dumped.contains(userinfo), "{dumped}");
    assert!(dumped.contains(KEEPER));
    assert!(dumped.contains("[secret]"));
    assert!(dumped.contains("omitted"));
}

#[test]
fn url_userinfo_is_rewritten_and_plain_urls_stay() {
    let marker = "MARK-userinfo";
    let args = json!({
        "url": format!("https://user:{marker}@host/path"),
        "note": format!("see https://a:{marker}@[::1]:443/x and https://plain.example/{KEEPER}"),
        "user_only": "https://alice@host/path",
    });

    let stored = sanitize::args("tab.navigate", &args);
    let dumped = serde_json::to_string(&stored).unwrap();

    assert!(!dumped.contains(marker), "{dumped}");
    assert!(dumped.contains("https://[secret]@host/path"));
    assert!(dumped.contains("https://[secret]@[::1]:443/x"));
    assert!(dumped.contains(&format!("https://plain.example/{KEEPER}")));
    assert_eq!(stored["user_only"], "https://alice@host/path");
}

#[test]
fn five_mb_delivery_is_omitted_and_fits() {
    let marker = "MARK-screenshot";
    let mut data = String::from(marker);
    data.push_str(&"A".repeat(FIVE_MB - marker.len()));
    let result = json!({
        "mime": "image/png",
        "size": data.len(),
        "url": format!("https://signed.example/{KEEPER}"),
        "inline_base64": data,
    });

    let stored = sanitize::result("tab.screenshot", &result);
    let bounded = sanitize::bound(stored.clone(), 64);
    let dumped = serde_json::to_string(&bounded).unwrap();

    assert!(!dumped.contains(marker), "{dumped}");
    assert_eq!(stored["inline_base64"]["omitted"], "artifact data");
    assert_eq!(
        stored["inline_base64"]["bytes"].as_u64(),
        Some(FIVE_MB as u64)
    );
    assert_eq!(
        stored["url"].as_str(),
        Some("https://signed.example/kept-public")
    );
    assert!(dumped.len() <= 64 * 1024, "{}", dumped.len());
}

#[test]
fn bound_cuts_on_a_utf8_boundary_and_fits() {
    let text = "𐍈".repeat(40);
    let value = json!({"text": text});
    let original = serde_json::to_string(&value).unwrap();
    let cap = 80;
    let bounded = sanitize::fit(value, cap);
    let encoded = serde_json::to_string(&bounded).unwrap();
    let head = bounded["head"].as_str().unwrap();

    assert!(encoded.len() <= cap, "{}", encoded.len());
    assert_eq!(bounded["truncated"], true);
    assert_eq!(bounded["bytes"].as_u64(), Some(original.len() as u64));
    assert!(original.is_char_boundary(head.len()));
    assert_eq!(&original[..head.len()], head);
    assert!(head.len() < original.len());
}

#[test]
fn bound_leaves_a_small_value_alone() {
    let value = json!({"ok": true});

    assert_eq!(sanitize::fit(value.clone(), 64), value);
}

fn fixtures(op: &str, marker: &str) -> (Value, Value) {
    match op {
        "tab.cookies_set" => (
            json!({"tab_id": KEEPER, "cookies": [{"name": "a", "value": marker}]}),
            json!({"set": KEEPER}),
        ),
        "tab.cookies_get" => (
            json!({"urls": [KEEPER]}),
            json!({"cookies": [{"name": "a", "value": marker}]}),
        ),
        "tab.upload_file" => (
            json!({"selector": KEEPER, "files": [{"name": "a.txt", "data": marker}]}),
            json!({"ok": KEEPER}),
        ),
        "artifact.fetch" | "tab.screenshot" => (
            json!({"artifact_id": KEEPER}),
            json!({"mime": "image/png", "url": format!("https://signed.example/{KEEPER}"), "inline_base64": marker}),
        ),
        "tab.navigate" => (
            json!({"url": format!("https://example.com/{marker}")}),
            json!({"title": KEEPER}),
        ),
        other => panic!("no fixture for {other}"),
    }
}

async fn scratch_app(env: &[(&str, &str)]) -> (TempDir, Arc<App>) {
    let dir = tempfile::tempdir().unwrap();
    let paths = Paths {
        config_dir: dir.path().join("config"),
        data_dir: dir.path().join("data"),
        state_dir: dir.path().join("state"),
        runtime_dir: dir.path().join("run").join("brr"),
    };
    fs::create_dir_all(&paths.config_dir).unwrap();
    fs::write(paths.config_file(), CONFIG_WITH_FILE_VAULT).unwrap();
    let pairs: Vec<(String, String)> = env
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    let (loaded, sources) = settings::load(&paths.config_file(), &pairs).unwrap();

    let app = App::start(Boot {
        paths,
        settings: loaded,
        sources,
        env: pairs,
        display_env: DisplayEnv::default(),
        path_env: OsString::new(),
        cft_base_url: String::new(),
        version: "0.0.0-test",
    })
    .await
    .unwrap();

    (dir, app)
}

fn client() -> CallClient {
    CallClient {
        client_id: ClientId::new(),
        kind: ClientKind::Mcp,
        label: "test".to_owned(),
        implicit: false,
    }
}

async fn stored(app: &App) -> u32 {
    app.store
        .run(|c| mcp_call::count_before(c, i64::MAX))
        .await
        .unwrap()
}

async fn label_stored(app: &App, label: &str) -> bool {
    let label = label.to_owned();
    app.store
        .run(move |c| {
            c.query_row(
                "SELECT EXISTS(SELECT 1 FROM mcp_call WHERE client_label = ?1)",
                [label],
                |row| row.get::<_, i64>(0),
            )
            .map(|found| found != 0)
            .map_err(crate::internal)
        })
        .await
        .unwrap()
}

async fn until_label(app: &App, label: &str) {
    time::timeout(SETTLE, async {
        while !label_stored(app, label).await {
            task::yield_now().await;
        }
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn log_calls_false_records_nothing() {
    let (_dir, app) = scratch_app(&[("BRR_MCP__LOG_CALLS", "false")]).await;
    let op = crate::ops::find("tab.navigate").unwrap();

    assert!(
        CallRecord::start(&app, &client(), op, &json!({"url": "https://example.com"})).is_none()
    );
    assert_eq!(stored(&app).await, 0);
}

#[tokio::test]
async fn drop_without_finish_records_cancelled() {
    let (_dir, app) = scratch_app(&[]).await;
    let op = crate::ops::find("tab.navigate").unwrap();
    let record = CallRecord::start(
        &app,
        &client(),
        op,
        &json!({"url": "https://user:MARK-drop@host/path"}),
    )
    .unwrap();
    drop(record);
    until_label(&app, "test").await;

    let id = app
        .store
        .run(|c| mcp_call::list(c, &mcp_call::McpCallFilter::default(), 1, None))
        .await
        .unwrap()
        .0[0]
        .id;
    let call = app.store.run(move |c| mcp_call::get(c, &id)).await.unwrap();

    assert!(!call.ok);
    assert_eq!(call.error_code.as_deref(), Some("cancelled"));
    assert!(call.error_message.is_none());
    let dumped = serde_json::to_string(&call.args).unwrap();
    assert!(!dumped.contains("MARK-drop"), "{dumped}");
    assert!(dumped.contains("[secret]"));
}

#[tokio::test]
async fn writer_trims_to_log_max_rows() {
    // log_max_rows cannot be set below 1000, so this is the smallest trim the writer can prove.
    // The queue holds 64, so each batch stays under that and waits until its last row is stored.
    let (_dir, app) = scratch_app(&[("BRR_MCP__LOG_MAX_ROWS", "1000")]).await;
    let op = crate::ops::find("tab.navigate").unwrap();

    for batch in (1..=1_100).step_by(50) {
        let end = (batch + 49).min(1_100);
        for n in batch..=end {
            let mut caller = client();
            caller.label = n.to_string();
            let record = CallRecord::start(&app, &caller, op, &json!({"n": n})).unwrap();
            let result: Result<Value, brr_core::Error> = Ok(json!({"n": n}));
            record.finish(&result);
        }
        until_label(&app, &end.to_string()).await;
    }

    time::timeout(SETTLE, async {
        while stored(&app).await != 1000 {
            task::yield_now().await;
        }
    })
    .await
    .unwrap();
    assert_eq!(app.mcp_log.dropped(), 0);
    assert!(label_stored(&app, "1100").await);
    assert!(!label_stored(&app, "1").await);
}
