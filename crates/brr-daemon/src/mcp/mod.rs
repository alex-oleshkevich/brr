use std::{
    collections::HashMap,
    sync::{Arc, OnceLock},
};

use axum::{
    Json, Router,
    body::{self, Body},
    extract::{Query, Request},
    http::{StatusCode, request::Parts},
    middleware::{self, Next},
    response::{IntoResponse, Response},
};
use brr_core::{ClientId, ClientKind, Error, Toolset, Via, web::text_render};
use rmcp::{
    ErrorData, RoleServer, ServerHandler,
    model::{
        CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock,
        GetSkillRequestParams, GetSkillResult, JsonObject, ListResourcesResult, ListSkillsResult,
        ListToolsResult, PaginatedRequestParams, ReadResourceRequestParams, ReadResourceResponse,
        ReadResourceResult, ResourceContents, ServerCapabilities, ServerConfig, Tool,
        ToolAnnotations,
    },
    service::RequestContext,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
    },
};
use schemars::{Schema, SchemaGenerator, generate::SchemaSettings};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::{
    app::{App, Ctx},
    ops::{self, OpRegistration},
};

const SERVER_NAME: &str = "brr";
const CLIENT_ID_ARG: &str = "client_id";
const CLIENT_ID_HELP: &str = "from client_create; omit for a one-off call";
const PARSE_ERROR: i32 = -32700;
const INVALID_REQUEST: i32 = -32600;
const INVALID_PARAMS: i32 = -32602;
// A stdio Client is the Forward backend's own; creating more from there is useless.
const CLIENT_CREATE_OP: &str = "client.create";
// Text of the limit error that `body::to_bytes` returns when the body is over the cap.
const LIMIT_ERROR: &str = "length limit exceeded";
const INLINE_FIELD: &str = "inline_base64";
const MIME_FIELD: &str = "mime";
const PDF_MIME: &str = "application/pdf";
const PDF_URI: &str = "brr://capture.pdf";

mod forward;
mod skill;

pub use forward::{Ensure, Forwarder};
pub use skill::SKILL_MD;

#[cfg(test)]
mod tests;

#[derive(Deserialize)]
struct ToolsetsQuery {
    toolsets: Option<String>,
}

pub enum Backend {
    Local(Arc<App>),
    Forward(Forwarder),
}

pub struct McpServer {
    backend: Backend,
    toolsets: Option<Vec<Toolset>>,
}

impl McpServer {
    pub fn new(backend: Backend, toolsets: Option<Vec<Toolset>>) -> McpServer {
        McpServer { backend, toolsets }
    }

    fn toolsets(
        &self,
        context: &RequestContext<RoleServer>,
    ) -> Result<Option<Vec<Toolset>>, ErrorData> {
        if self.toolsets.is_some() {
            return Ok(self.toolsets.clone());
        }

        let asked = match context.extensions.get::<Parts>() {
            Some(parts) => {
                let Query(query) = Query::<ToolsetsQuery>::try_from_uri(&parts.uri)
                    .map_err(|e| ErrorData::invalid_params(e.to_string(), None))?;

                query
                    .toolsets
                    .as_deref()
                    .map(Toolset::parse_list)
                    .transpose()
                    .map_err(|e| ErrorData::invalid_params(e.to_string(), None))?
            }
            None => None,
        };

        Ok(match (&self.backend, asked) {
            (_, Some(asked)) => Some(asked),
            (Backend::Local(app), None) => Some(app.settings().mcp.default_toolsets.clone()),
            // `brr mcp` resolves the setting itself and passes its list in.
            (Backend::Forward(_), None) => None,
        })
    }

    fn tool(&self, op: &OpRegistration) -> Option<Tool> {
        let spec = op.spec;
        let schemas = schemas(op)?;
        // An op with its own client_id (client.end, lease.list) keeps its meaning.
        let input = match self.backend {
            Backend::Local(_) if !schemas.declares_client_id => &schemas.input_with_client_id,
            _ => &schemas.input,
        };

        Some(
            Tool::new(spec.mcp_tool?, spec.summary, Arc::clone(input))
                .annotate(ToolAnnotations::new().read_only(spec.read_only)),
        )
    }

    async fn disabled(&self) -> Result<Vec<String>, ErrorData> {
        match &self.backend {
            Backend::Local(app) => Ok(app.settings().mcp.disabled_tools.clone()),
            Backend::Forward(forwarder) => Ok(forwarder
                .tools()
                .await
                .map_err(|e| ErrorData::internal_error(e.to_string(), None))?
                .into_iter()
                .filter(|tool| !tool.enabled)
                .map(|tool| tool.name)
                .collect()),
        }
    }

    fn selected(&self, toolsets: Option<&Vec<Toolset>>, op: &OpRegistration) -> bool {
        let forwarded_create =
            matches!(self.backend, Backend::Forward(_)) && op.spec.name == CLIENT_CREATE_OP;

        !forwarded_create && toolsets.is_none_or(|toolsets| toolsets.contains(&op.spec.toolset))
    }

    async fn run(
        &self,
        op: &'static OpRegistration,
        mut input: JsonObject,
    ) -> Result<Value, Error> {
        let declares_client_id = schemas(op).is_some_and(|schemas| schemas.declares_client_id);
        let client_id = if declares_client_id {
            None
        } else {
            match input.remove(CLIENT_ID_ARG) {
                Some(Value::String(client_id)) => Some(ClientId::parse(&client_id)?),
                Some(_) => return Err(ops::invalid(CLIENT_ID_ARG, "must be a string")),
                None => None,
            }
        };
        let input = Value::Object(input);

        match &self.backend {
            Backend::Local(app) => match client_id {
                Some(client_id) => {
                    let client = app.clients.resolve(app, &client_id).await?;

                    ops::dispatch(
                        Ctx {
                            app: Arc::clone(app),
                            client,
                            via: Via::Mcp,
                        },
                        op,
                        input,
                    )
                    .await
                }
                None => {
                    let guard = app.clients.implicit(app, ClientKind::Mcp);
                    let ctx = Ctx {
                        app: Arc::clone(app),
                        client: guard.client.clone(),
                        via: Via::Mcp,
                    };

                    let result = ops::dispatch(ctx, op, input).await;
                    guard.finish().await;

                    result
                }
            },
            // brr mcp owns this Client and its Hold.
            Backend::Forward(forwarder) => forwarder.call(op.spec.name, &input).await,
        }
    }
}

impl ServerHandler for McpServer {
    fn get_info(&self) -> ServerConfig {
        let capabilities = ServerCapabilities::builder()
            .enable_tools()
            .enable_resources()
            .enable_skills()
            .build();
        let mut config = ServerConfig::new(capabilities).with_instructions(skill::INSTRUCTIONS);
        config.server_info.name = SERVER_NAME.to_string();
        config.server_info.version = env!("CARGO_PKG_VERSION").to_string();

        config
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let toolsets = self.toolsets(&context)?;
        let disabled = self.disabled().await?;
        let tools = ops::all()
            .into_iter()
            .filter(|op| self.selected(toolsets.as_ref(), op))
            .filter(|op| !is_disabled(op, &disabled))
            .filter_map(|op| self.tool(op))
            .collect();

        Ok(ListToolsResult::with_all_items(tools))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let unknown =
            || ErrorData::invalid_params(format!("unknown tool `{}`", request.name), None);
        let op = ops::find_mcp(&request.name).ok_or_else(unknown)?;
        // A tool outside the selected toolsets is not listed, so it is not callable either.
        if !self.selected(self.toolsets(&context)?.as_ref(), op) {
            return Err(unknown());
        }

        let outcome = self.run(op, request.arguments.unwrap_or_default()).await;
        let result = match outcome.and_then(|value| success(op, value)) {
            Ok(result) => result,
            Err(error) => {
                let body = error.body();
                let text = format!("{}: {}\n{}", body.code, body.message, json!(body));

                CallToolResult::error(vec![ContentBlock::text(text)])
            }
        };

        Ok(result.into())
    }

    async fn list_skills(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListSkillsResult, ErrorData> {
        Ok(ListSkillsResult::with_all_items(vec![skill::skill()]))
    }

    async fn get_skill(
        &self,
        request: GetSkillRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetSkillResult, ErrorData> {
        if request.uri != skill::SKILL_URI {
            return Err(ErrorData::invalid_params(
                format!("no skill at `{}`", request.uri),
                None,
            ));
        }

        Ok(GetSkillResult::new(skill::skill()))
    }

    async fn list_resources(
        &self,
        _request: Option<PaginatedRequestParams>,
        _context: RequestContext<RoleServer>,
    ) -> Result<ListResourcesResult, ErrorData> {
        Ok(ListResourcesResult::with_all_items(vec![skill::resource()]))
    }

    async fn read_resource(
        &self,
        request: ReadResourceRequestParams,
        _context: RequestContext<RoleServer>,
    ) -> Result<ReadResourceResponse, ErrorData> {
        if request.uri != skill::SKILL_URI {
            return Err(ErrorData::resource_not_found(
                format!("no resource at `{}`", request.uri),
                None,
            ));
        }

        Ok(ReadResourceResult::new(vec![skill::contents()]).into())
    }
}

fn is_disabled(op: &OpRegistration, disabled: &[String]) -> bool {
    op.spec
        .mcp_tool
        .is_some_and(|tool| disabled.iter().any(|name| name == tool))
}

// A result is sent once, as text: a web op as its rendered text, any other op as JSON. An inline image
// or PDF goes first as its own block, and the text leaves its bytes out.
fn success(op: &OpRegistration, mut value: Value) -> Result<CallToolResult, Error> {
    if let Some(render) = text_render(op.spec.name) {
        let text = render(&value)?;

        return Ok(CallToolResult::success(vec![ContentBlock::text(text)]));
    }

    let file = value
        .get(INLINE_FIELD)
        .and_then(Value::as_str)
        .zip(value.get(MIME_FIELD).and_then(Value::as_str))
        .and_then(|(data, mime)| file_block(data, mime));
    if file.is_some()
        && let Some(fields) = value.as_object_mut()
    {
        fields.remove(INLINE_FIELD);
    }

    let mut content = Vec::from_iter(file);
    content.push(ContentBlock::text(value.to_string()));

    Ok(CallToolResult::success(content))
}

fn file_block(data: &str, mime: &str) -> Option<ContentBlock> {
    if mime.starts_with("image/") {
        return Some(ContentBlock::image(data, mime));
    }

    (mime == PDF_MIME).then(|| {
        ContentBlock::resource(ResourceContents::blob(data, PDF_URI).with_mime_type(PDF_MIME))
    })
}

pub fn router(app: Arc<App>) -> Router {
    Router::new()
        .fallback_service(service(app))
        .layer(middleware::from_fn(screen))
}

// rmcp answers a body that is not valid JSON with 415 plain text, and a `tools/call` with the wrong
// shape as an unknown method (404); both are JSON-RPC errors.
async fn screen(request: Request, next: Next) -> Response {
    let (parts, body) = request.into_parts();
    let bytes = match body::to_bytes(body, crate::http::MAX_REQUEST_BYTES).await {
        Ok(bytes) => bytes,
        Err(error)
            if std::error::Error::source(&error).is_some_and(|e| e.to_string() == LIMIT_ERROR) =>
        {
            return rpc_error(
                StatusCode::PAYLOAD_TOO_LARGE,
                &Value::Null,
                INVALID_REQUEST,
                "request body too large",
            );
        }
        Err(error) => {
            return rpc_error(
                StatusCode::BAD_REQUEST,
                &Value::Null,
                INVALID_REQUEST,
                &format!("cannot read the request body: {error}"),
            );
        }
    };

    if parts.method == axum::http::Method::POST {
        let message = match serde_json::from_slice::<Value>(&bytes) {
            Ok(message) => message,
            Err(e) => {
                return rpc_error(
                    StatusCode::BAD_REQUEST,
                    &Value::Null,
                    PARSE_ERROR,
                    &format!("Parse error: {e}"),
                );
            }
        };

        if let Some(problem) = bad_tool_call(&message) {
            let id = message.get("id").unwrap_or(&Value::Null);

            return rpc_error(
                StatusCode::BAD_REQUEST,
                id,
                INVALID_PARAMS,
                &format!("Invalid params: {problem}"),
            );
        }
    }

    next.run(Request::from_parts(parts, Body::from(bytes)))
        .await
}

fn bad_tool_call(message: &Value) -> Option<&'static str> {
    if message.get("method").and_then(Value::as_str) != Some("tools/call") {
        return None;
    }

    let Some(params) = message.get("params").and_then(Value::as_object) else {
        return Some("`params` must be an object");
    };
    if !params.get("name").is_some_and(Value::is_string) {
        return Some("`name` must be the tool name, a string");
    }

    match params.get("arguments") {
        None | Some(Value::Null | Value::Object(_)) => None,
        Some(_) => Some("`arguments` must be an object"),
    }
}

fn rpc_error(status: StatusCode, id: &Value, code: i32, message: &str) -> Response {
    let body = json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } });

    (status, Json(body)).into_response()
}

fn service(app: Arc<App>) -> StreamableHttpService<McpServer, NeverSessionManager> {
    // ADR 0002: no Host or Origin checks, the daemon may bind a non-loopback address.
    let config = StreamableHttpServerConfig::default()
        .disable_allowed_hosts()
        .disable_allowed_origins()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_max_request_body_bytes(crate::http::MAX_REQUEST_BYTES);

    StreamableHttpService::new(
        move || Ok(McpServer::new(Backend::Local(Arc::clone(&app)), None)),
        Arc::new(NeverSessionManager::default()),
        config,
    )
}

pub fn inline_schema(build: fn(&mut SchemaGenerator) -> Schema) -> JsonObject {
    let mut generator = SchemaSettings::draft2020_12()
        .with(|settings| settings.inline_subschemas = true)
        .into_generator();

    match serde_json::to_value(build(&mut generator)) {
        Ok(Value::Object(schema)) => schema,
        _ => JsonObject::new(),
    }
}

struct Schemas {
    declares_client_id: bool,
    input: Arc<JsonObject>,
    input_with_client_id: Arc<JsonObject>,
}

// Built once: a schema is a pure function of the op, and every call and listing needs it.
fn schemas(op: &OpRegistration) -> Option<&'static Schemas> {
    static SCHEMAS: OnceLock<HashMap<&'static str, Schemas>> = OnceLock::new();

    SCHEMAS
        .get_or_init(|| {
            ops::all()
                .into_iter()
                .map(|op| {
                    let spec = op.spec;
                    let declares_client_id = inline_schema(spec.input_schema)
                        .get("properties")
                        .is_some_and(|properties| properties.get(CLIENT_ID_ARG).is_some());
                    let schemas = Schemas {
                        declares_client_id,
                        input: object_schema(spec.input_schema, false),
                        input_with_client_id: object_schema(spec.input_schema, true),
                    };

                    (spec.name, schemas)
                })
                .collect()
        })
        .get(op.spec.name)
}

// MCP wants a self-contained object schema: subschemas inline, no $defs to dangle.
fn object_schema(
    build: fn(&mut SchemaGenerator) -> Schema,
    with_client_id: bool,
) -> Arc<JsonObject> {
    let mut schema = inline_schema(build);
    schema.insert("type".to_string(), json!("object"));

    if with_client_id
        && let Some(properties) = schema
            .entry("properties")
            .or_insert_with(|| json!({}))
            .as_object_mut()
    {
        properties.insert(
            CLIENT_ID_ARG.to_string(),
            json!({ "type": "string", "description": CLIENT_ID_HELP }),
        );
    }

    Arc::new(schema)
}
