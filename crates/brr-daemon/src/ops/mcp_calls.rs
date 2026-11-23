use brr_core::{
    ClientId, Error, Http, McpCall, McpCallId, McpCallSummary, Method, OperationSpec, Page,
    Toolset, schema,
};
use brr_store::mcp_call::{self, McpCallFilter};
use futures::{FutureExt, future::BoxFuture};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{OpRegistration, output, parse};
use crate::app::Ctx;

static LIST: OperationSpec = OperationSpec {
    name: "mcp_call.list",
    group: "mcp_call",
    toolset: Toolset::System,
    summary: "List logged MCP calls, newest first",
    http: Http {
        method: Method::Get,
        path: "/v1/mcp/calls",
    },
    cli: &["mcp-call", "list"],
    cli_positional: &[],
    mcp_tool: None,
    read_only: true,
    capability: None,
    input_schema: schema::<ListInput>,
    output_schema: schema::<ListOutput>,
};

static GET: OperationSpec = OperationSpec {
    name: "mcp_call.get",
    group: "mcp_call",
    toolset: Toolset::System,
    summary: "Show one logged MCP call",
    http: Http {
        method: Method::Get,
        path: "/v1/mcp/calls/{id}",
    },
    cli: &["mcp-call", "get"],
    cli_positional: &["id"],
    mcp_tool: None,
    read_only: true,
    capability: None,
    input_schema: schema::<GetInput>,
    output_schema: schema::<McpCall>,
};

inventory::submit!(OpRegistration {
    spec: &LIST,
    handler: list
});
inventory::submit!(OpRegistration {
    spec: &GET,
    handler: get
});

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct ListInput {
    tool: Option<String>,
    client_id: Option<ClientId>,
    ok: Option<bool>,
    since: Option<i64>,
    until: Option<i64>,
    limit: Option<u32>,
    cursor: Option<String>,
}

#[derive(Serialize, JsonSchema)]
struct ListOutput {
    calls: Vec<McpCallSummary>,
    next_cursor: Option<String>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct GetInput {
    id: McpCallId,
}

fn list(ctx: Ctx, input: Value) -> BoxFuture<'static, Result<Value, Error>> {
    async move {
        let input: ListInput = parse(input)?;
        let page = Page::new(input.limit, input.cursor);
        let filter = McpCallFilter {
            tool: input.tool,
            client_id: input.client_id,
            ok: input.ok,
            since: input.since,
            until: input.until,
        };
        let limit = page.limit;
        let cursor = page.cursor;
        let (calls, next_cursor) = ctx
            .app
            .store
            .run(move |c| mcp_call::list(c, &filter, limit, cursor.as_deref()))
            .await?;

        output(&ListOutput { calls, next_cursor })
    }
    .boxed()
}

fn get(ctx: Ctx, input: Value) -> BoxFuture<'static, Result<Value, Error>> {
    async move {
        let input: GetInput = parse(input)?;
        let found = ctx
            .app
            .store
            .run(move |c| mcp_call::get(c, &input.id))
            .await?;

        output(&found)
    }
    .boxed()
}
