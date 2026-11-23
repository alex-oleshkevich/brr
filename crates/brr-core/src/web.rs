use schemars::JsonSchema;
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::Value;

use crate::{
    error::Error,
    id::{BuildId, InstanceId, PoolId, ProxyId, TabId},
    model::{BuildSource, CaptchaType},
};

#[cfg(test)]
mod tests;

pub const MAX_FETCH_MANY: usize = 10;
pub const MAX_FETCH_CONCURRENCY: u8 = 4;
pub const DEFAULT_FETCH_CONCURRENCY: u8 = 3;
pub const MAX_SEARCH_LIMIT: u32 = 30;

pub type TextRender = fn(&Value) -> Result<String, Error>;

const FETCH_OP: &str = "web.fetch";
const FETCH_MANY_OP: &str = "web.fetch_many";
const SEARCH_OP: &str = "web.search";
const OUTCOME_KEY: &str = "outcome";
const STATUS_OK: &str = "ok";
const STATUS_ERROR: &str = "error";
const SNAPSHOT_KEY: &str = "snapshot";
const PDF_TEXT_KEY: &str = "text";
const DOC_SEPARATOR: &str = "---\n";

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchEngine {
    Google,
    Duckduckgo,
    Brave,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContentMode {
    #[default]
    Main,
    Full,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContentType {
    Page,
    Pdf,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Recency {
    Day,
    Week,
    Month,
    Year,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FetchProxy {
    Off,
    Auto,
    ProxyId(ProxyId),
    PoolId(PoolId),
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BlockReason {
    // serde snake_case only breaks on uppercase, so Http403 would be "http403".
    #[serde(rename = "http_403")]
    Http403,
    #[serde(rename = "http_429")]
    Http429,
    #[serde(rename = "http_503")]
    Http503,
    Challenge,
    Captcha,
    CaptchaBudget,
    NoResultsMarkup,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(rename_all = "snake_case", tag = "outcome")]
pub enum AttemptOutcome {
    Ok,
    Skipped { reason: String },
    Blocked { reason: BlockReason },
    Failed { code: String, message: String },
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct Attempt {
    pub engine: BuildSource,
    pub result: AttemptOutcome,
    pub ms: u64,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SolvedBy {
    Provider,
    Human,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct CaptchaOutcome {
    pub captcha_type: CaptchaType,
    pub solved_by: SolvedBy,
}

#[derive(Deserialize, JsonSchema, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct FetchParams {
    pub url: String,
    pub mode: Option<ContentMode>,
    pub engines: Option<Vec<BuildSource>>,
    pub proxy: Option<String>,
    pub locale: Option<String>,
    pub timeout: Option<u64>,
    pub cursor: Option<String>,
    pub keep: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FetchResult {
    pub url: String,
    pub final_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub status: Option<u16>,
    pub title: String,
    pub content_type: ContentType,
    pub engine: BuildSource,
    pub build_id: BuildId,
    pub build_version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub captcha: Option<CaptchaOutcome>,
    pub attempts: Vec<Attempt>,
    pub text: String,
    pub total_bytes: u32,
    pub text_truncated: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub instance_id: Option<InstanceId>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tab_id: Option<TabId>,
}

#[derive(Deserialize, JsonSchema, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct FetchManyParams {
    pub urls: Vec<String>,
    pub concurrency: Option<u8>,
    pub mode: Option<ContentMode>,
    pub engines: Option<Vec<BuildSource>>,
    pub proxy: Option<String>,
    pub locale: Option<String>,
    pub timeout: Option<u64>,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum FetchManyItem {
    Ok {
        result: Box<FetchResult>,
    },
    Error {
        url: String,
        code: String,
        message: String,
    },
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FetchManyResult {
    pub results: Vec<FetchManyItem>,
}

#[derive(Deserialize, JsonSchema, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct SearchParams {
    pub query: String,
    pub engine: Option<SearchEngine>,
    pub limit: Option<u32>,
    pub recency: Option<Recency>,
    pub region: Option<String>,
    pub locale: Option<String>,
    pub proxy: Option<String>,
    pub engines: Option<Vec<BuildSource>>,
    pub timeout: Option<u64>,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SearchResult {
    pub query: String,
    pub engine: SearchEngine,
    pub browser: BuildSource,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub proxy: Option<String>,
    pub attempts: Vec<Attempt>,
    pub results: Vec<SearchHit>,
}

pub fn text_render(op: &str) -> Option<TextRender> {
    match op {
        FETCH_OP => Some(render_fetch_value),
        FETCH_MANY_OP => Some(render_fetch_many_value),
        SEARCH_OP => Some(render_search_value),
        _ => None,
    }
}

pub fn render_fetch(result: &FetchResult) -> Result<String, Error> {
    let mut lines = Vec::new();
    let source = snake(&result.engine)?;

    push_quoted(&mut lines, "url", &result.url)?;
    push_quoted(&mut lines, "final_url", &result.final_url)?;
    if let Some(status) = result.status {
        push_plain(&mut lines, "status", status);
    }
    push_quoted(&mut lines, "title", &result.title)?;
    push_plain(&mut lines, "content_type", snake(&result.content_type)?);
    push_plain(&mut lines, "engine", &source);
    push_plain(
        &mut lines,
        "build",
        quote(&format!(
            "{source} {} ({})",
            result.build_version, result.build_id
        ))?,
    );
    if let Some(proxy) = &result.proxy {
        push_quoted(&mut lines, "proxy", proxy)?;
    }
    if let Some(captcha) = &result.captcha {
        push_captcha(&mut lines, captcha)?;
    }
    push_attempts(&mut lines, &result.attempts)?;
    push_plain(&mut lines, "total_bytes", result.total_bytes);
    push_plain(&mut lines, "text_truncated", result.text_truncated);
    if let Some(cursor) = &result.next_cursor {
        push_quoted(&mut lines, "next_cursor", cursor)?;
    }
    if let Some(instance_id) = &result.instance_id {
        push_quoted(&mut lines, "instance_id", &instance_id.to_string())?;
    }
    if let Some(tab_id) = &result.tab_id {
        push_quoted(&mut lines, "tab_id", &tab_id.to_string())?;
    }

    let text_key = match result.content_type {
        ContentType::Page => SNAPSHOT_KEY,
        ContentType::Pdf => PDF_TEXT_KEY,
    };
    push_block(&mut lines, text_key, &result.text);

    Ok(finish(lines))
}

pub fn render_fetch_many(result: &FetchManyResult) -> Result<String, Error> {
    let mut out = String::new();

    for (index, item) in result.results.iter().enumerate() {
        if index > 0 {
            out.push_str(DOC_SEPARATOR);
        }
        out.push_str(&render_item(item)?);
    }

    Ok(out)
}

pub fn render_search(result: &SearchResult) -> Result<String, Error> {
    let mut lines = Vec::new();

    push_quoted(&mut lines, "query", &result.query)?;
    push_plain(&mut lines, "engine", snake(&result.engine)?);
    push_plain(&mut lines, "browser", snake(&result.browser)?);
    if let Some(proxy) = &result.proxy {
        push_quoted(&mut lines, "proxy", proxy)?;
    }
    push_attempts(&mut lines, &result.attempts)?;
    push_hits(&mut lines, &result.results)?;

    Ok(finish(lines))
}

fn render_fetch_value(value: &serde_json::Value) -> Result<String, Error> {
    render_fetch(&from_value(value)?)
}

fn render_fetch_many_value(value: &serde_json::Value) -> Result<String, Error> {
    render_fetch_many(&from_value(value)?)
}

fn render_search_value(value: &serde_json::Value) -> Result<String, Error> {
    render_search(&from_value(value)?)
}

fn render_item(item: &FetchManyItem) -> Result<String, Error> {
    match item {
        FetchManyItem::Ok { result } => {
            let body = render_fetch(result)?;
            Ok(format!("status: {STATUS_OK}\n{body}"))
        }
        FetchManyItem::Error { url, code, message } => Ok(format!(
            "status: {STATUS_ERROR}\nurl: {}\ncode: {}\nmessage: {}\n",
            quote(url)?,
            quote(code)?,
            quote(message)?,
        )),
    }
}

fn push_captcha(lines: &mut Vec<String>, captcha: &CaptchaOutcome) -> Result<(), Error> {
    lines.push("captcha:".to_string());
    lines.push(format!("  captcha_type: {}", snake(&captcha.captcha_type)?));
    lines.push(format!("  solved_by: {}", snake(&captcha.solved_by)?));

    Ok(())
}

fn push_attempts(lines: &mut Vec<String>, attempts: &[Attempt]) -> Result<(), Error> {
    if attempts.is_empty() {
        lines.push("attempts: []".to_string());
        return Ok(());
    }

    lines.push("attempts:".to_string());
    for attempt in attempts {
        lines.push(format!("  - engine: {}", snake(&attempt.engine)?));
        lines.push(format!("    outcome: {}", outcome_name(&attempt.result)?));
        match &attempt.result {
            AttemptOutcome::Ok => {}
            AttemptOutcome::Skipped { reason } => {
                lines.push(format!("    reason: {}", quote(reason)?));
            }
            AttemptOutcome::Blocked { reason } => {
                lines.push(format!("    reason: {}", snake(reason)?));
            }
            AttemptOutcome::Failed { code, message } => {
                lines.push(format!("    code: {}", quote(code)?));
                lines.push(format!("    message: {}", quote(message)?));
            }
        }
        lines.push(format!("    ms: {}", attempt.ms));
    }

    Ok(())
}

fn push_hits(lines: &mut Vec<String>, hits: &[SearchHit]) -> Result<(), Error> {
    if hits.is_empty() {
        lines.push("results: []".to_string());
        return Ok(());
    }

    lines.push("results:".to_string());
    for hit in hits {
        lines.push(format!("  - title: {}", quote(&hit.title)?));
        lines.push(format!("    url: {}", quote(&hit.url)?));
        lines.push(format!("    snippet: {}", quote(&hit.snippet)?));
    }

    Ok(())
}

fn push_block(lines: &mut Vec<String>, key: &str, text: &str) {
    lines.push(format!("{key}: |"));
    if text.is_empty() {
        return;
    }

    for line in text.split('\n') {
        lines.push(format!("  {line}"));
    }
}

fn push_quoted(lines: &mut Vec<String>, key: &str, value: &str) -> Result<(), Error> {
    lines.push(format!("{key}: {}", quote(value)?));
    Ok(())
}

fn push_plain(lines: &mut Vec<String>, key: &str, value: impl std::fmt::Display) {
    lines.push(format!("{key}: {value}"));
}

fn finish(lines: Vec<String>) -> String {
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

fn quote(value: &str) -> Result<String, Error> {
    serde_json::to_string(value).map_err(internal)
}

fn snake<T: Serialize>(value: &T) -> Result<String, Error> {
    match serde_json::to_value(value).map_err(internal)? {
        Value::String(name) => Ok(name),
        other => Err(Error::Internal {
            message: format!("expected a snake_case name, got {other}"),
        }),
    }
}

fn outcome_name(outcome: &AttemptOutcome) -> Result<String, Error> {
    let value = serde_json::to_value(outcome).map_err(internal)?;
    value
        .get(OUTCOME_KEY)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| Error::Internal {
            message: "attempt outcome has no name".to_string(),
        })
}

fn from_value<T: DeserializeOwned>(value: &Value) -> Result<T, Error> {
    T::deserialize(value).map_err(internal)
}

fn internal(error: impl std::fmt::Display) -> Error {
    Error::Internal {
        message: error.to_string(),
    }
}
