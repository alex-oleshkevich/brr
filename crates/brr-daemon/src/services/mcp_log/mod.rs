use std::{
    fmt::Write,
    sync::{
        Arc, Weak,
        atomic::{AtomicU64, Ordering},
    },
    time::Instant,
};

use brr_core::{Error, McpCall, McpCallId, now_ms};
use brr_store::mcp_call;
use serde_json::Value;
use tokio::sync::mpsc;
use tracing::warn;

use crate::{
    app::{App, CallClient},
    ops::OpRegistration,
};

mod sanitize;

#[cfg(test)]
mod tests;

const LOG_QUEUE: usize = 64;
const TRIM_EVERY: u32 = 100;
const CANCELLED: &str = "cancelled";

pub struct McpLog {
    tx: mpsc::Sender<McpCall>,
    dropped: AtomicU64,
}

pub struct CallRecord {
    app: Arc<App>,
    tool: String,
    op_name: &'static str,
    client_id: brr_core::ClientId,
    client_label: String,
    started: Instant,
    args: Value,
    max_kb: u32,
    done: bool,
}

impl McpLog {
    pub fn channel() -> (McpLog, mpsc::Receiver<McpCall>) {
        let (tx, rx) = mpsc::channel(LOG_QUEUE);

        (
            McpLog {
                tx,
                dropped: AtomicU64::new(0),
            },
            rx,
        )
    }

    pub fn dropped(&self) -> u64 {
        self.dropped.load(Ordering::Relaxed)
    }

    pub fn render_metrics(&self, out: &mut String) {
        let dropped = self.dropped();
        let _ = writeln!(
            out,
            "# HELP brr_mcp_log_dropped_total MCP call log rows dropped because the writer queue was full"
        );
        let _ = writeln!(out, "# TYPE brr_mcp_log_dropped_total counter");
        let _ = writeln!(out, "brr_mcp_log_dropped_total {dropped}");
    }

    fn enqueue(&self, call: McpCall) {
        if self.tx.try_send(call).is_err() {
            self.dropped.fetch_add(1, Ordering::Relaxed);
        }
    }
}

pub fn spawn(app: &Arc<App>, rx: mpsc::Receiver<McpCall>) {
    tokio::spawn(write_loop(Arc::downgrade(app), rx));
}

impl CallRecord {
    pub fn start(
        app: &Arc<App>,
        client: &CallClient,
        op: &'static OpRegistration,
        args: &Value,
    ) -> Option<CallRecord> {
        let settings = app.settings();
        if !settings.mcp.log_calls {
            return None;
        }

        let max_kb = settings.mcp.log_max_kb;
        let tool = op.spec.mcp_tool.unwrap_or(op.spec.name).to_owned();

        Some(CallRecord {
            app: Arc::clone(app),
            tool,
            op_name: op.spec.name,
            client_id: client.client_id.clone(),
            client_label: client.label.clone(),
            started: Instant::now(),
            args: sanitize::bound(sanitize::args(op.spec.name, args), max_kb),
            max_kb,
            done: false,
        })
    }

    pub fn finish(mut self, result: &Result<Value, Error>) {
        self.done = true;
        let outcome = self.outcome(result);
        self.record(outcome);
    }

    fn outcome(&self, result: &Result<Value, Error>) -> Outcome {
        match result {
            Ok(value) => Outcome {
                ok: true,
                error_code: None,
                error_message: None,
                result: Some(sanitize::bound(
                    sanitize::result(self.op_name, value),
                    self.max_kb,
                )),
            },
            Err(error) => {
                let body = error.body();
                let message = sanitize::error_message(self.op_name, &body.message)
                    .map(|message| sanitize::bound_message(message, self.max_kb));

                Outcome {
                    ok: false,
                    error_code: Some(body.code),
                    error_message: message,
                    result: None,
                }
            }
        }
    }

    fn record(&self, outcome: Outcome) {
        let duration_ms = u64::try_from(self.started.elapsed().as_millis()).unwrap_or(u64::MAX);
        self.app.mcp_log.enqueue(McpCall {
            id: McpCallId::new(),
            ts: now_ms(),
            client_id: self.client_id.clone(),
            client_label: self.client_label.clone(),
            tool: self.tool.clone(),
            args: self.args.clone(),
            ok: outcome.ok,
            error_code: outcome.error_code,
            error_message: outcome.error_message,
            result: outcome.result,
            duration_ms,
        });
    }
}

impl Drop for CallRecord {
    fn drop(&mut self) {
        if self.done {
            return;
        }

        self.record(Outcome {
            ok: false,
            error_code: Some(CANCELLED.to_owned()),
            error_message: None,
            result: None,
        });
    }
}

struct Outcome {
    ok: bool,
    error_code: Option<String>,
    error_message: Option<String>,
    result: Option<Value>,
}

async fn write_loop(app: Weak<App>, mut rx: mpsc::Receiver<McpCall>) {
    trim_now(&app).await;

    let mut since_trim = 0u32;
    loop {
        let Some(call) = rx.recv().await else {
            return;
        };
        let Some(live) = app.upgrade() else {
            return;
        };

        if let Err(error) = live.store.run(move |c| mcp_call::insert(c, &call)).await {
            warn!(error = format!("{error:#}"), "mcp call not logged");
            continue;
        }

        since_trim += 1;
        if since_trim < TRIM_EVERY {
            continue;
        }

        trim_now(&app).await;
        since_trim = 0;
    }
}

async fn trim_now(app: &Weak<App>) {
    let Some(app) = app.upgrade() else {
        return;
    };
    let max_rows = app.settings().mcp.log_max_rows;
    if let Err(error) = app.store.run(move |c| mcp_call::trim(c, max_rows)).await {
        warn!(error = format!("{error:#}"), "mcp call log trim failed");
    }
}
