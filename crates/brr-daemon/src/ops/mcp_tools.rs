use brr_core::{Empty, Error, Http, McpToolInfo, Method, OperationSpec, Toolset, schema};
use futures::{FutureExt, future::BoxFuture};
use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use super::{OpRegistration, all, output};
use crate::app::Ctx;

static TOOLS: OperationSpec = OperationSpec {
    name: "mcp.tools",
    group: "mcp",
    toolset: Toolset::System,
    summary: "List the MCP tools and whether Settings leaves each one enabled",
    http: Http {
        method: Method::Get,
        path: "/v1/mcp/tools",
    },
    cli: &["mcp-tools"],
    cli_positional: &[],
    mcp_tool: None,
    read_only: true,
    capability: None,
    input_schema: schema::<Empty>,
    output_schema: schema::<ToolsOutput>,
};

inventory::submit!(OpRegistration {
    spec: &TOOLS,
    handler: tools
});

#[derive(Serialize, JsonSchema)]
struct ToolsOutput {
    tools: Vec<McpToolInfo>,
}

fn tools(ctx: Ctx, _input: Value) -> BoxFuture<'static, Result<Value, Error>> {
    async move {
        let settings = ctx.app.settings();
        let tools = all()
            .into_iter()
            .filter_map(|op| {
                let spec = op.spec;
                let name = spec.mcp_tool?;

                Some(McpToolInfo {
                    name: name.to_string(),
                    op: spec.name.to_string(),
                    toolset: spec.toolset,
                    summary: spec.summary.to_string(),
                    read_only: spec.read_only,
                    enabled: !settings.mcp.disabled_tools.iter().any(|n| n == name),
                })
            })
            .collect();

        output(&ToolsOutput { tools })
    }
    .boxed()
}
