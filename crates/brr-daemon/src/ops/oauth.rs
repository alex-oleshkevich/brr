use brr_core::{Empty, Error, Http, Method, OperationSpec, Toolset, model::OauthGrant, schema};
use brr_store::oauth;
use futures::{FutureExt, future::BoxFuture};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{OpRegistration, output, parse};
use crate::app::Ctx;

const ALL: &str = "all";

static LIST: OperationSpec = OperationSpec {
    name: "oauth_grant.list",
    group: "oauth_grant",
    toolset: Toolset::System,
    summary: "List the OAuth grants agents hold, newest first",
    http: Http {
        method: Method::Get,
        path: "/v1/oauth/grants",
    },
    cli: &["oauth-grant", "list"],
    cli_positional: &[],
    mcp_tool: None,
    read_only: true,
    capability: None,
    input_schema: schema::<Empty>,
    output_schema: schema::<ListOutput>,
};

static REVOKE: OperationSpec = OperationSpec {
    name: "oauth_grant.revoke",
    group: "oauth_grant",
    toolset: Toolset::System,
    summary: "Revoke an OAuth grant, or every grant with the id `all`; its agent must connect again",
    http: Http {
        method: Method::Delete,
        path: "/v1/oauth/grants/{id}",
    },
    cli: &["oauth-grant", "revoke"],
    cli_positional: &["id"],
    mcp_tool: None,
    read_only: false,
    capability: None,
    input_schema: schema::<RevokeInput>,
    output_schema: schema::<RevokeOutput>,
};

inventory::submit!(OpRegistration {
    spec: &LIST,
    handler: list
});
inventory::submit!(OpRegistration {
    spec: &REVOKE,
    handler: revoke
});

#[derive(Serialize, JsonSchema)]
struct ListOutput {
    grants: Vec<OauthGrant>,
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
struct RevokeInput {
    id: String,
}

#[derive(Serialize, JsonSchema)]
struct RevokeOutput {
    revoked: u32,
}

fn list(ctx: Ctx, input: Value) -> BoxFuture<'static, Result<Value, Error>> {
    async move {
        parse::<Empty>(input)?;
        let grants = ctx.app.store.run(|c| oauth::grants(c)).await?;

        output(&ListOutput { grants })
    }
    .boxed()
}

fn revoke(ctx: Ctx, input: Value) -> BoxFuture<'static, Result<Value, Error>> {
    async move {
        let input: RevokeInput = parse(input)?;
        let revoked = ctx
            .app
            .store
            .run(move |c| match input.id.as_str() {
                ALL => oauth::revoke_all(c),
                grant_id => match oauth::revoke(c, grant_id)? {
                    0 => Err(Error::NotFound {
                        what: format!("oauth grant {grant_id}"),
                    }),
                    revoked => Ok(revoked),
                },
            })
            .await?;

        output(&RevokeOutput { revoked })
    }
    .boxed()
}
