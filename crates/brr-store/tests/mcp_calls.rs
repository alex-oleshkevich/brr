use brr_core::{ClientId, Error, McpCall, McpCallId};
use brr_store::{Store, mcp_call, mcp_call::McpCallFilter};
use serde_json::json;
use test_case::test_case;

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
async fn insert_and_get_round_trip() -> Result<(), Error> {
    let store = Store::open_in_memory()?;
    let ok = call_at(BASE, "web.fetch", true);
    let failed = call_at(BASE + 1, "web.search", false);
    let (ok_id, failed_id) = (ok.id, failed.id);
    let (expected_ok, expected_failed) = (ok.clone(), failed.clone());

    let (got_ok, got_failed, missing) = store
        .run(move |c| {
            mcp_call::insert(c, &ok)?;
            mcp_call::insert(c, &failed)?;
            Ok((
                mcp_call::get(c, &ok_id)?,
                mcp_call::get(c, &failed_id)?,
                mcp_call::get(c, &McpCallId::new()),
            ))
        })
        .await?;

    assert_eq!(got_ok, expected_ok);
    assert_eq!(got_failed, expected_failed);
    assert!(got_failed.result.is_none());
    assert!(matches!(missing, Err(Error::NotFound { .. })));

    Ok(())
}

#[test_case(McpCallFilter { tool: Some("web.fetch".into()), ..Default::default() }, 3 ; "tool")]
#[test_case(McpCallFilter { ok: Some(false), ..Default::default() }, 2 ; "ok")]
#[test_case(McpCallFilter { since: Some(BASE + 1), until: Some(BASE + 3), ..Default::default() }, 2 ; "since inclusive until exclusive")]
#[test_case(McpCallFilter::default(), 5 ; "none")]
#[tokio::test]
async fn list_filters(filter: McpCallFilter, expected: usize) -> Result<(), Error> {
    let store = Store::open_in_memory()?;
    let calls = vec![
        call_at(BASE, "web.fetch", true),
        call_at(BASE + 1, "web.fetch", false),
        call_at(BASE + 2, "web.search", true),
        call_at(BASE + 3, "web.fetch", true),
        call_at(BASE + 4, "web.search", false),
    ];

    let (rows, _) = store
        .run(move |c| {
            for call in &calls {
                mcp_call::insert(c, call)?;
            }
            mcp_call::list(c, &filter, 50, None)
        })
        .await?;

    assert_eq!(rows.len(), expected);
    assert!(rows.windows(2).all(|w| w[0].ts > w[1].ts));

    Ok(())
}

#[tokio::test]
async fn list_filters_by_client() -> Result<(), Error> {
    let store = Store::open_in_memory()?;
    let mine = call_at(BASE, "web.fetch", true);
    let filter = McpCallFilter {
        client_id: Some(mine.client_id.clone()),
        ..Default::default()
    };
    let other = call_at(BASE + 1, "web.fetch", true);
    let id = mine.id;

    let (rows, _) = store
        .run(move |c| {
            mcp_call::insert(c, &mine)?;
            mcp_call::insert(c, &other)?;
            mcp_call::list(c, &filter, 50, None)
        })
        .await?;

    assert_eq!(rows.iter().map(|r| r.id).collect::<Vec<_>>(), vec![id]);

    Ok(())
}

#[tokio::test]
async fn list_paginates_newest_first() -> Result<(), Error> {
    let store = Store::open_in_memory()?;
    let calls: Vec<McpCall> = (0..5)
        .map(|i| call_at(BASE + i, "web.fetch", true))
        .collect();
    let expected: Vec<McpCallId> = calls.iter().rev().map(|c| c.id).collect();

    let (first, second, third) = store
        .run(move |c| {
            for call in &calls {
                mcp_call::insert(c, call)?;
            }
            let filter = McpCallFilter::default();
            let (first, cursor) = mcp_call::list(c, &filter, 2, None)?;
            let (second, cursor) = mcp_call::list(c, &filter, 2, cursor.as_deref())?;
            let (third, end) = mcp_call::list(c, &filter, 2, cursor.as_deref())?;
            assert!(end.is_none());
            Ok((first, second, third))
        })
        .await?;

    let ids: Vec<McpCallId> = first
        .iter()
        .chain(&second)
        .chain(&third)
        .map(|r| r.id)
        .collect();

    assert_eq!(ids, expected);

    Ok(())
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

#[tokio::test]
async fn count_and_delete_before() -> Result<(), Error> {
    let store = Store::open_in_memory()?;
    let calls: Vec<McpCall> = (0..4)
        .map(|i| call_at(BASE + i, "web.fetch", true))
        .collect();

    let (counted, deleted, left) = store
        .run(move |c| {
            for call in &calls {
                mcp_call::insert(c, call)?;
            }
            let counted = mcp_call::count_before(c, BASE + 2)?;
            let deleted = mcp_call::delete_before(c, BASE + 2)?;
            Ok((counted, deleted, mcp_call::count_before(c, BASE + 100)?))
        })
        .await?;

    assert_eq!((counted, deleted, left), (2, 2, 2));

    Ok(())
}
