use brr_core::{
    Error,
    web::{FetchManyParams, FetchManyResult, FetchParams, FetchResult, SearchParams, SearchResult},
};
use serde_json::Value;

use super::{invalid, output, parse};
use crate::{app::Ctx, services::web};

const KEEP_FIELD: &str = "keep";
const KEEP_MANY: &str =
    "fetch_many never keeps Tabs; use web_fetch with keep for the page to work on";

macro_rules! web_op {
    ($spec:ident, $name:literal, $path:literal, $cli:literal, $positional:literal, $summary:literal, $input:ty, $output:ty, $run:ident) => {
        static $spec: brr_core::OperationSpec = brr_core::OperationSpec {
            name: concat!("web.", $name),
            group: "web",
            toolset: brr_core::Toolset::Web,
            summary: $summary,
            http: brr_core::Http {
                method: brr_core::Method::Post,
                path: concat!("/v1/web/", $path),
            },
            cli: &["web", $cli],
            cli_positional: &[$positional],
            mcp_tool: Some(concat!("web_", $name)),
            read_only: false,
            capability: None,
            input_schema: brr_core::schema::<$input>,
            output_schema: brr_core::schema::<$output>,
        };

        const _: () = {
            fn handler(
                ctx: Ctx,
                input: Value,
            ) -> futures::future::BoxFuture<'static, Result<Value, Error>> {
                futures::FutureExt::boxed($run(ctx, input))
            }

            inventory::submit!(super::OpRegistration {
                spec: &$spec,
                handler
            });
        };
    };
}

web_op!(
    FETCH,
    "fetch",
    "fetch",
    "fetch",
    "url",
    "Open a URL in a throwaway fingerprinted browser and return its main content as an ARIA YAML tree (PDFs as text); escalates to the next browser when the site blocks, pages long results by cursor",
    FetchParams,
    FetchResult,
    fetch
);
web_op!(
    FETCH_MANY,
    "fetch_many",
    "fetch-many",
    "fetch-many",
    "urls",
    "Fetch up to 10 URLs at once like web_fetch, one result or error per URL",
    FetchManyParams,
    FetchManyResult,
    fetch_many
);
web_op!(
    SEARCH,
    "search",
    "search",
    "search",
    "query",
    "Search Google, DuckDuckGo or Brave in a throwaway browser and return the organic results",
    SearchParams,
    SearchResult,
    search
);

async fn fetch(ctx: Ctx, input: Value) -> Result<Value, Error> {
    let params: FetchParams = parse(input)?;

    output(&web::fetch(&ctx.app, &ctx.client, params).await?)
}

// FetchManyParams has no keep, so it would be rejected as an unknown field without naming it.
async fn fetch_many(ctx: Ctx, input: Value) -> Result<Value, Error> {
    if input.get(KEEP_FIELD).is_some() {
        return Err(invalid(KEEP_FIELD, KEEP_MANY));
    }
    let params: FetchManyParams = parse(input)?;

    output(&web::fetch_many(&ctx.app, &ctx.client, params).await?)
}

async fn search(ctx: Ctx, input: Value) -> Result<Value, Error> {
    let params: SearchParams = parse(input)?;

    output(&web::search(&ctx.app, &ctx.client, params).await?)
}
