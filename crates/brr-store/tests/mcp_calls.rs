use brr_core::{ClientId, Error, McpCall, McpCallId};
use brr_store::{Store, mcp_call, mcp_call::McpCallFilter};
use serde_json::json;

const BASE: i64 = 1_700_000_000_000;

fn call_at(ts: i64, tool: &str, ok: bool) -> McpCall {
    McpCall {
        id: McpCallId::new(),
        ts,
        client_id: ClientId::new(),
        client_label: "agent".to_string(),
        tool: tool.to_string(),
        args: json!({"url": "https://example.com"}),
        ok,
        error_code: (!ok).then(|| "Timeout".to_string()),
        error_message: (!ok).then(|| "timed out".to_string()),
        result: ok.then(|| json!({"status": 200})),
        duration_ms: 12,
    }
}

#[tokio::test]
async fn trim_keeps_newest() -> Result<(), Error> {
    let store = Store::open_in_memory()?;
    let calls: Vec<McpCall> = (0..5)
        .map(|i| call_at(BASE + i, "web.fetch", true))
        .collect();
    let newest: Vec<McpCallId> = calls.iter().rev().take(2).map(|c| c.id).collect();

    let (deleted, kept, again) = store
        .run(move |c| {
            for call in &calls {
                mcp_call::insert(c, call)?;
            }
            let deleted = mcp_call::trim(c, 2)?;
            let (kept, _) = mcp_call::list(c, &McpCallFilter::default(), 50, None)?;
            Ok((deleted, kept, mcp_call::trim(c, 2)?))
        })
        .await?;

    assert_eq!(deleted, 3);
    assert_eq!(kept.iter().map(|r| r.id).collect::<Vec<_>>(), newest);
    assert_eq!(again, 0);

    Ok(())
}
