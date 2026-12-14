#![allow(clippy::unwrap_used)]

use crate::common;

use std::collections::HashSet;

use brr_core::{ErrorBody, InstanceId};
use brr_daemon::ops;
use serde_json::{Value, json};

use common::{listen, rpc, scratch_app};

const ROUTE_MISSING: &str = "route";
const EVENT_STREAM: &str = "text/event-stream";
// events.watch holds the request open for its whole timeout otherwise.
const WATCH_NOW: &str = "?timeout_ms=0";
const WATCH_OP: &str = "events.watch";
// Human overrides (LC6) belong to the person in the UI: no CLI command and no agent tool. The
// daemon log has `brr daemon logs`, which reads the file without a daemon.
const NO_CLI: [&str; 4] = [
    "tab.take_over",
    "tab.hand_back",
    "tab.human_done",
    "system.log",
];
// The companion download is a zip a person installs into their browser.
const NO_MCP_TOOL: [&str; 90] = [
    "tab.take_over",
    "tab.hand_back",
    "tab.human_done",
    "extension.companion",
    "artifact.delete",
    "backup.create",
    "backup.delete",
    "backup.list_all",
    "backup.restore",
    "bitwarden.connect",
    "bitwarden.disconnect",
    "bitwarden.items",
    "bitwarden.link",
    "bitwarden.status",
    "bitwarden.sync",
    "build.detect",
    "build.get",
    "build.install",
    "build.list",
    "build.remove",
    "captcha.balance",
    "captcha.settings_get",
    "captcha.settings_set",
    "captcha.stats",
    "credential.create",
    "credential.delete",
    "credential.import",
    "credential.update",
    "events.list",
    "events.watch",
    "extension.add",
    "extension.list",
    "extension.remove",
    "extension.update",
    "host.check",
    "host.create",
    "host.delete",
    "host.get",
    "host.list",
    "host.update",
    "instance.log",
    "limits.get",
    "limits.set",
    "login_check.create",
    "login_check.delete",
    "login_check.list",
    "login_check.run",
    "login_check.update",
    "mcp.tools",
    "mcp_call.get",
    "mcp_call.list",
    "oauth_grant.list",
    "oauth_grant.revoke",
    "pool.create",
    "pool.delete",
    "pool.list",
    "pool.update",
    "profile.bookmarks_export",
    "profile.bookmarks_import",
    "profile.cookies_export",
    "profile.cookies_import",
    "profile.export",
    "profile.extensions_get",
    "profile.extensions_set",
    "profile.import",
    "profile.reapply_template",
    "proxy.check",
    "proxy.create",
    "proxy.delete",
    "proxy.import",
    "proxy.list",
    "proxy.update",
    "retention.get",
    "retention.set",
    "retention.sweep",
    "settings.get",
    "settings.set",
    "storage.backend_get",
    "storage.backend_set",
    "storage.backend_test",
    "system.info",
    "system.log",
    "template.create",
    "template.delete",
    "template.get",
    "template.list",
    "template.save_from_profile",
    "template.update",
    "usage.history",
    "usage.traffic",
];

fn valid_name(name: &str) -> bool {
    let Some((group, action)) = name.split_once('.') else {
        return false;
    };
    let word =
        |part: &str| !part.is_empty() && part.chars().all(|c| c.is_ascii_lowercase() || c == '_');

    word(group) && word(action)
}

fn unique<T: std::hash::Hash + Eq>(what: &str, values: impl Iterator<Item = T>) {
    let mut seen = HashSet::new();

    for value in values {
        assert!(seen.insert(value), "duplicate {what}");
    }
}

#[test]
fn names_follow_group_dot_action() {
    for op in ops::all() {
        let spec = op.spec;

        assert!(valid_name(spec.name), "{}", spec.name);
        assert!(
            spec.name.starts_with(&format!("{}.", spec.group)),
            "{} is not in group {}",
            spec.name,
            spec.group
        );
    }
}

#[test]
fn registry_entries_are_unique_and_complete() {
    let all = ops::all();

    unique("name", all.iter().map(|op| op.spec.name));
    unique(
        "route",
        all.iter()
            .map(|op| (op.spec.http.method, op.spec.http.path)),
    );
    unique("mcp tool", all.iter().filter_map(|op| op.spec.mcp_tool));
    unique(
        "cli path",
        all.iter()
            .map(|op| op.spec.cli)
            .filter(|cli| !cli.is_empty()),
    );

    for op in &all {
        assert_eq!(
            op.spec.mcp_tool.is_none(),
            NO_MCP_TOOL.contains(&op.spec.name),
            "{} mcp tool",
            op.spec.name
        );
        assert_eq!(
            op.spec.cli.is_empty(),
            NO_CLI.contains(&op.spec.name),
            "{} cli path",
            op.spec.name
        );
    }
}

#[tokio::test]
async fn every_tool_is_listed_with_its_positionals() {
    let (_dir, app) = scratch_app().await;
    let addr = listen(&app).await;
    let body = rpc(addr, "", "tools/list", json!({})).await;
    let tools = body["result"]["tools"].as_array().unwrap();

    for op in ops::all() {
        let spec = op.spec;
        let Some(mcp_tool) = spec.mcp_tool else {
            continue;
        };
        let tool = tools
            .iter()
            .find(|tool| tool["name"] == mcp_tool)
            .unwrap_or_else(|| panic!("{} is not listed", spec.name));

        for name in spec.cli_positional {
            assert!(
                tool["inputSchema"]["properties"].get(*name).is_some(),
                "{}: positional {name} is not an input property",
                spec.name
            );
        }
    }
}

#[tokio::test]
async fn every_route_is_mounted() {
    let (_dir, app) = scratch_app().await;
    let addr = listen(&app).await;
    let client = reqwest::Client::new();

    for op in ops::all() {
        let spec = op.spec;
        let mut path = spec.http.path.to_string();
        while let (Some(open), Some(close)) = (path.find('{'), path.find('}')) {
            path.replace_range(open..=close, &InstanceId::new().to_string());
        }
        if spec.name == WATCH_OP {
            path.push_str(WATCH_NOW);
        }

        let method = reqwest::Method::from_bytes(
            format!("{:?}", spec.http.method).to_uppercase().as_bytes(),
        )
        .unwrap();
        let response = client
            .request(method, format!("http://{addr}{path}"))
            .send()
            .await
            .unwrap();
        let status = response.status();
        let streams = response
            .headers()
            .get("content-type")
            .is_some_and(|value| value == EVENT_STREAM);
        if streams {
            continue;
        }

        let body: Value = response.json().await.unwrap();
        if status.is_success() {
            continue;
        }

        let error: ErrorBody = serde_json::from_value(body).unwrap();
        let missing = error.code == "NotFound" && error.details["what"] == ROUTE_MISSING;
        assert!(!missing, "{} {path} is not mounted", spec.name);
    }
}
