use brr_core::{ClientId, Error, McpCall, McpCallId, McpCallSummary, Page};
use rusqlite::{Connection, Row, params};

use crate::{
    Json, Text, col, first_or_not_found, internal, json_col, next_cursor, opt_json_col,
    parse_cursor, parse_cursor_pair, query,
};

const TABLE: &str = "mcp_call";
const COLUMNS: &str = "id, ts, client_id, client_label, tool, args, ok, error_code, error_message, result, duration_ms";
const SUMMARY_COLUMNS: &str = "id, ts, client_id, client_label, tool, ok, error_code, duration_ms";

#[derive(Debug, Default, Clone)]
pub struct McpCallFilter {
    pub tool: Option<String>,
    pub client_id: Option<ClientId>,
    pub ok: Option<bool>,
    pub since: Option<i64>,
    pub until: Option<i64>,
}

fn decode(row: &Row) -> rusqlite::Result<McpCall> {
    Ok(McpCall {
        id: col(row, "id")?,
        ts: row.get("ts")?,
        client_id: col(row, "client_id")?,
        client_label: row.get("client_label")?,
        tool: row.get("tool")?,
        args: json_col(row, "args")?,
        ok: row.get("ok")?,
        error_code: row.get("error_code")?,
        error_message: row.get("error_message")?,
        result: opt_json_col(row, "result")?,
        duration_ms: row.get("duration_ms")?,
    })
}

fn decode_summary(row: &Row) -> rusqlite::Result<McpCallSummary> {
    Ok(McpCallSummary {
        id: col(row, "id")?,
        ts: row.get("ts")?,
        client_id: col(row, "client_id")?,
        client_label: row.get("client_label")?,
        tool: row.get("tool")?,
        ok: row.get("ok")?,
        error_code: row.get("error_code")?,
        duration_ms: row.get("duration_ms")?,
    })
}

pub fn insert(c: &Connection, call: &McpCall) -> Result<(), Error> {
    c.execute(
        &format!(
            "INSERT INTO mcp_call ({COLUMNS}) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11)"
        ),
        params![
            Text(&call.id),
            call.ts,
            Text(&call.client_id),
            call.client_label,
            call.tool,
            Json(&call.args),
            call.ok,
            call.error_code,
            call.error_message,
            call.result.as_ref().map(Json),
            call.duration_ms,
        ],
    )
    .map_err(internal)?;

    Ok(())
}

// Keeps the newest `max_rows` by (ts, id).
pub fn trim(c: &Connection, max_rows: u32) -> Result<u32, Error> {
    let deleted = c
        .execute(
            "DELETE FROM mcp_call WHERE id IN
                 (SELECT id FROM mcp_call ORDER BY ts DESC, id DESC LIMIT -1 OFFSET ?1)",
            params![max_rows],
        )
        .map_err(internal)?;

    u32::try_from(deleted).map_err(internal)
}

pub fn list(
    c: &Connection,
    filter: &McpCallFilter,
    limit: u32,
    cursor: Option<&str>,
) -> Result<(Vec<McpCallSummary>, Option<String>), Error> {
    let page = Page {
        limit,
        cursor: cursor.map(str::to_string),
    };
    let after = match cursor.map(parse_cursor_pair).transpose()? {
        Some((ts, id)) => Some((parse_cursor::<i64>(&ts)?, id)),
        None => None,
    };
    let rows = query(
        c,
        TABLE,
        &format!(
            "SELECT {SUMMARY_COLUMNS} FROM mcp_call
             WHERE (?1 IS NULL OR (ts, id) < (?1, ?2))
               AND (?3 IS NULL OR tool = ?3)
               AND (?4 IS NULL OR client_id = ?4)
               AND (?5 IS NULL OR ok = ?5)
               AND (?6 IS NULL OR ts >= ?6)
               AND (?7 IS NULL OR ts < ?7)
             ORDER BY ts DESC, id DESC LIMIT ?8"
        ),
        params![
            after.as_ref().map(|(ts, _)| ts),
            after.as_ref().map(|(_, id)| id),
            filter.tool,
            filter.client_id.as_ref().map(Text),
            filter.ok,
            filter.since,
            filter.until,
            page.limit
        ],
        decode_summary,
    )?;
    let next = next_cursor(&rows, &page, |s| format!("{}\u{1f}{}", s.ts, s.id));

    Ok((rows, next))
}

pub fn get(c: &Connection, id: &McpCallId) -> Result<McpCall, Error> {
    let rows = query(
        c,
        TABLE,
        &format!("SELECT {COLUMNS} FROM mcp_call WHERE id = ?1"),
        params![Text(id)],
        decode,
    )?;

    first_or_not_found(rows, format!("mcp call {id}"))
}

pub fn count_before(c: &Connection, cutoff: i64) -> Result<u32, Error> {
    c.query_row(
        "SELECT COUNT(*) FROM mcp_call WHERE ts < ?1",
        params![cutoff],
        |row| row.get(0),
    )
    .map_err(internal)
}

pub fn delete_before(c: &Connection, cutoff: i64) -> Result<u32, Error> {
    let deleted = c
        .execute("DELETE FROM mcp_call WHERE ts < ?1", params![cutoff])
        .map_err(internal)?;

    u32::try_from(deleted).map_err(internal)
}
