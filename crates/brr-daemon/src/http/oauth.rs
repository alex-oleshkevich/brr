use std::sync::Arc;

use axum::{
    Form, Json, Router,
    extract::{FromRequest, Query, Request, State, rejection::JsonRejection},
    http::{
        HeaderMap, StatusCode,
        header::{AUTHORIZATION, CACHE_CONTROL, CONTENT_TYPE},
    },
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use base64::{
    Engine,
    engine::general_purpose::{STANDARD, URL_SAFE_NO_PAD},
};
use brr_core::{Error, now_ms, sha256_hex};
use brr_store::{
    Connection,
    oauth::{self, Client, Code},
};
use reqwest::Url;
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use ulid::Ulid;

use super::{
    auth::{self, Auth, MS_PER_S},
    ops::ApiError,
};
use crate::app::App;

pub const AUTHORIZATION_SERVER_PATH: &str = "/.well-known/oauth-authorization-server";
pub const PROTECTED_RESOURCE_PATH: &str = "/.well-known/oauth-protected-resource";
pub const PROTECTED_MCP_PATH: &str = "/.well-known/oauth-protected-resource/mcp";
pub const AUTHORIZE_PATH: &str = "/oauth/authorize";
pub const TOKEN_PATH: &str = "/oauth/token";
pub const REGISTER_PATH: &str = "/oauth/register";
pub const MCP_PATH: &str = "/mcp";
const NO_STORE: &str = "no-store";
const JSON_TYPE: &str = "application/json";
const BASIC_PREFIX: &str = "Basic ";
const CODE_TTL_MS: i64 = 60_000;
const ACCESS_TTL_S: i64 = 3600;
const REFRESH_TTL_MS: i64 = 30 * 24 * 60 * 60 * 1000;
const MAX_CLIENTS: u32 = 1000;
const MAX_REDIRECT_URIS: usize = 5;
const MAX_REDIRECT_URI_LEN: usize = 512;
const MAX_CLIENT_NAME_CHARS: usize = 128;
const MAX_CLIENT_ID_LEN: usize = 64;
const UNNAMED_CLIENT: &str = "unnamed client";
const UNREGISTERED_CLIENT: &str = "unregistered client";
const LOOPBACK_HOSTS: [&str; 3] = ["localhost", "127.0.0.1", "[::1]"];
const HTTPS: &str = "https";
const HTTP: &str = "http";
const RESPONSE_TYPE_CODE: &str = "code";
const S256: &str = "S256";
const SCOPE: &str = "mcp";
const GRANT_CODE: &str = "authorization_code";
const GRANT_REFRESH: &str = "refresh_token";
const ALLOW: &str = "allow";
const CONSENT_PAGE: &str = include_str!("consent.html");
const KEY_FIELD: &str = r#"<label for="key">Operator key</label>
    <input id="key" name="key" type="password" autocomplete="current-password" required autofocus>"#;
const LOOPBACK_WARNING: &str = r#"<p class="warning">This address is on the computer that runs the agent. Allow only if you started this connection there.</p>"#;
const WRONG_KEY: &str = "Wrong operator key";
const BAD_CLIENT: &str =
    "client_id is missing or malformed; connect the agent again so it registers";
const BAD_REDIRECT: &str = "redirect_uri must be https, or http on localhost, 127.0.0.1 or [::1]";
const UNREGISTERED_REDIRECT: &str =
    "redirect_uri is not registered for this client; connect the agent again so it registers";
const TOO_MANY_CLIENTS: &str =
    "too many agents are registered; unused ones are removed after a day, retry then";

#[derive(Deserialize)]
struct AuthorizeQuery {
    response_type: Option<String>,
    client_id: Option<String>,
    redirect_uri: Option<String>,
    code_challenge: Option<String>,
    code_challenge_method: Option<String>,
    resource: Option<String>,
    state: Option<String>,
}

#[derive(Deserialize)]
struct Decision {
    decision: String,
    key: Option<String>,
}

#[derive(Deserialize)]
struct Registration {
    redirect_uris: Vec<String>,
    client_name: Option<String>,
}

#[derive(Deserialize)]
struct TokenRequest {
    grant_type: String,
    code: Option<String>,
    redirect_uri: Option<String>,
    code_verifier: Option<String>,
    refresh_token: Option<String>,
    resource: Option<String>,
    client_id: Option<String>,
}

struct Authorization {
    client_id: String,
    client_name: String,
    redirect_uri: String,
    challenge: String,
}

struct TokenError {
    status: StatusCode,
    error: &'static str,
    description: &'static str,
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route(AUTHORIZATION_SERVER_PATH, get(authorization_server))
        .route(PROTECTED_RESOURCE_PATH, get(protected_resource))
        .route(PROTECTED_MCP_PATH, get(protected_resource))
        .route(AUTHORIZE_PATH, get(authorize).post(decide))
        .route(TOKEN_PATH, post(token))
        .route(REGISTER_PATH, post(register))
}

// OAuth exists only with an operator key and a public URL that is https or this machine.
fn served(app: &App) -> Option<(&Auth, &str)> {
    let auth = app.auth.as_ref()?;

    Some((auth, auth.oauth_issuer()?))
}

fn not_found() -> Response {
    ApiError(auth::no_route()).into_response()
}

async fn authorization_server(State(app): State<Arc<App>>) -> Response {
    let Some((_, issuer)) = served(&app) else {
        return not_found();
    };

    Json(json!({
        "issuer": issuer,
        "authorization_endpoint": format!("{issuer}{AUTHORIZE_PATH}"),
        "token_endpoint": format!("{issuer}{TOKEN_PATH}"),
        "registration_endpoint": format!("{issuer}{REGISTER_PATH}"),
        "response_types_supported": [RESPONSE_TYPE_CODE],
        "grant_types_supported": [GRANT_CODE, GRANT_REFRESH],
        "code_challenge_methods_supported": [S256],
        "token_endpoint_auth_methods_supported": ["none"],
        "authorization_response_iss_parameter_supported": true,
        "scopes_supported": [SCOPE],
    }))
    .into_response()
}

async fn protected_resource(State(app): State<Arc<App>>) -> Response {
    let Some((_, issuer)) = served(&app) else {
        return not_found();
    };

    Json(json!({
        "resource": format!("{issuer}{MCP_PATH}"),
        "authorization_servers": [issuer],
        "scopes_supported": [SCOPE],
    }))
    .into_response()
}

async fn register(
    State(app): State<Arc<App>>,
    body: Result<Json<Registration>, JsonRejection>,
) -> Response {
    if served(&app).is_none() {
        return not_found();
    }
    let Ok(Json(registration)) = body else {
        return register_error(
            StatusCode::BAD_REQUEST,
            "invalid_client_metadata",
            "send JSON with redirect_uris",
        );
    };

    let uris = &registration.redirect_uris;
    if !(1..=MAX_REDIRECT_URIS).contains(&uris.len())
        || !uris.iter().all(|uri| redirect_allowed(uri))
    {
        return register_error(
            StatusCode::BAD_REQUEST,
            "invalid_redirect_uri",
            BAD_REDIRECT,
        );
    }
    let name = registration
        .client_name
        .unwrap_or_else(|| UNNAMED_CLIENT.to_string());
    if name.chars().count() > MAX_CLIENT_NAME_CHARS {
        return register_error(
            StatusCode::BAD_REQUEST,
            "invalid_client_metadata",
            "client_name is longer than 128 characters",
        );
    }

    let client = Client {
        id: format!("{:032x}", rand::random::<u128>()),
        name,
        redirect_uris: registration.redirect_uris,
    };
    let registered = json!({
        "client_id": client.id,
        "client_name": client.name,
        "redirect_uris": client.redirect_uris,
        "token_endpoint_auth_method": "none",
        "grant_types": [GRANT_CODE, GRANT_REFRESH],
        "response_types": [RESPONSE_TYPE_CODE],
    });
    let inserted = app
        .store
        .run(move |c| oauth::insert_client(c, &client, now_ms(), MAX_CLIENTS))
        .await;

    match inserted {
        Ok(true) => (StatusCode::CREATED, Json(registered)).into_response(),
        Ok(false) => register_error(
            StatusCode::TOO_MANY_REQUESTS,
            "temporarily_unavailable",
            TOO_MANY_CLIENTS,
        ),
        Err(error) => ApiError(error).into_response(),
    }
}

fn register_error(status: StatusCode, error: &str, description: &str) -> Response {
    (
        status,
        Json(json!({ "error": error, "error_description": description })),
    )
        .into_response()
}

async fn authorize(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<AuthorizeQuery>,
) -> Response {
    let Some((auth, issuer)) = served(&app) else {
        return not_found();
    };

    match validate(&app, issuer, &query).await {
        Ok(authorization) => consent(&authorization, auth.signed_in(&headers), None),
        Err(response) => response,
    }
}

async fn decide(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(query): Query<AuthorizeQuery>,
    Form(decision): Form<Decision>,
) -> Response {
    let Some((auth, issuer)) = served(&app) else {
        return not_found();
    };
    let authorization = match validate(&app, issuer, &query).await {
        Ok(authorization) => authorization,
        Err(response) => return response,
    };
    let state = query.state.as_deref();

    if decision.decision != ALLOW {
        return redirect(
            &authorization.redirect_uri,
            ("error", "access_denied"),
            state,
            issuer,
        );
    }
    let by_session = auth.signed_in(&headers) && auth.same_origin(&headers);
    let by_key = decision.key.as_deref().is_some_and(|key| auth.is_key(key));
    if !by_session && !by_key {
        return consent(&authorization, false, Some(WRONG_KEY));
    }

    let code = random_token();
    let hash = sha256_hex(code.as_bytes());
    let stored = Code {
        client_id: authorization.client_id.clone(),
        redirect_uri: authorization.redirect_uri.clone(),
        challenge: authorization.challenge.clone(),
        resource: format!("{issuer}{MCP_PATH}"),
    };
    let inserted = app
        .store
        .run(move |c| oauth::insert_code(c, &hash, &stored, now_ms() + CODE_TTL_MS))
        .await;
    if let Err(error) = inserted {
        return ApiError(error).into_response();
    }

    redirect(&authorization.redirect_uri, ("code", &code), state, issuer)
}

// A bad client or redirect_uri gets a page, never a redirect: brr cannot trust where it would go.
async fn validate(
    app: &Arc<App>,
    issuer: &str,
    query: &AuthorizeQuery,
) -> Result<Authorization, Response> {
    let client_id = query
        .client_id
        .clone()
        .filter(|id| valid_client_id(id))
        .ok_or_else(|| error_page(BAD_CLIENT))?;
    let redirect_uri = query
        .redirect_uri
        .clone()
        .filter(|uri| redirect_allowed(uri))
        .ok_or_else(|| error_page(BAD_REDIRECT))?;

    // Agents that registered with the old brr reuse their client_id: adopt it.
    let adopted = Client {
        id: client_id.clone(),
        name: UNREGISTERED_CLIENT.to_string(),
        redirect_uris: vec![redirect_uri.clone()],
    };
    let client = app
        .store
        .run(move |c| match oauth::client(c, &adopted.id)? {
            Some(client) => Ok(Some(client)),
            None => {
                Ok(oauth::insert_client(c, &adopted, now_ms(), MAX_CLIENTS)?.then_some(adopted))
            }
        })
        .await
        .map_err(|error| ApiError(error).into_response())?
        .ok_or_else(|| error_page(TOO_MANY_CLIENTS))?;
    if !client
        .redirect_uris
        .iter()
        .any(|registered| redirect_matches(registered, &redirect_uri))
    {
        return Err(error_page(UNREGISTERED_REDIRECT));
    }

    let state = query.state.as_deref();
    let fail = |error| redirect(&redirect_uri, ("error", error), state, issuer);
    if query.response_type.as_deref() != Some(RESPONSE_TYPE_CODE) {
        return Err(fail("unsupported_response_type"));
    }
    let Some(challenge) = query
        .code_challenge
        .clone()
        .filter(|_| query.code_challenge_method.as_deref() == Some(S256))
    else {
        return Err(fail("invalid_request"));
    };
    if query.resource.as_deref() != Some(format!("{issuer}{MCP_PATH}").as_str()) {
        return Err(fail("invalid_target"));
    }

    Ok(Authorization {
        client_id,
        client_name: client.name,
        redirect_uri,
        challenge,
    })
}

fn valid_client_id(id: &str) -> bool {
    (1..=MAX_CLIENT_ID_LEN).contains(&id.len())
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-')
}

fn redirect_allowed(uri: &str) -> bool {
    uri.len() <= MAX_REDIRECT_URI_LEN
        && Url::parse(uri).is_ok_and(|url| {
            let scheme = match url.scheme() {
                HTTPS => url.host_str().is_some(),
                HTTP => loopback(&url),
                _ => false,
            };

            scheme && url.fragment().is_none()
        })
}

fn loopback(url: &Url) -> bool {
    url.host_str()
        .is_some_and(|host| LOOPBACK_HOSTS.contains(&host))
}

// A loopback client listens on whatever port is free, so only its port may differ (RFC 8252 §7.3).
fn redirect_matches(registered: &str, requested: &str) -> bool {
    if registered == requested {
        return true;
    }

    match (Url::parse(registered), Url::parse(requested)) {
        (Ok(mut registered), Ok(mut requested))
            if registered.scheme() == HTTP && loopback(&registered) =>
        {
            let _ = registered.set_port(None);
            let _ = requested.set_port(None);

            registered == requested
        }
        _ => false,
    }
}

fn redirect(redirect_uri: &str, pair: (&str, &str), state: Option<&str>, issuer: &str) -> Response {
    let Ok(mut target) = Url::parse(redirect_uri) else {
        return error_page(BAD_REDIRECT);
    };

    let mut query = target.query_pairs_mut();
    query.append_pair(pair.0, pair.1);
    if let Some(state) = state {
        query.append_pair("state", state);
    }
    query.append_pair("iss", issuer);
    drop(query);

    Redirect::to(target.as_str()).into_response()
}

fn error_page(message: &str) -> Response {
    let mut page = (StatusCode::BAD_REQUEST, message.to_string()).into_response();
    auth::deny_framing(page.headers_mut());

    page
}

fn consent(authorization: &Authorization, signed_in: bool, error: Option<&str>) -> Response {
    let mut notes = String::new();
    if Url::parse(&authorization.redirect_uri).is_ok_and(|url| loopback(&url)) {
        notes.push_str(LOOPBACK_WARNING);
    }
    if let Some(error) = error {
        notes.push_str(&format!(
            r#"<p class="error" role="alert">{}</p>"#,
            escape(error)
        ));
    }
    let key_field = if signed_in { "" } else { KEY_FIELD };

    let html = CONSENT_PAGE
        .replace("{{client}}", &escape(&authorization.client_name))
        .replace("{{redirect_uri}}", &escape(&authorization.redirect_uri))
        .replace("{{notes}}", &notes)
        .replace("{{key_field}}", key_field);
    let status = if error.is_some() {
        StatusCode::UNAUTHORIZED
    } else {
        StatusCode::OK
    };
    let mut page = (status, Html(html)).into_response();
    auth::deny_framing(page.headers_mut());

    page
}

fn escape(text: &str) -> String {
    text.chars().fold(String::new(), |mut escaped, c| {
        match c {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&#39;"),
            c => escaped.push(c),
        }
        escaped
    })
}

fn random_token() -> String {
    URL_SAFE_NO_PAD.encode(rand::random::<[u8; 32]>())
}

async fn token(State(app): State<Arc<App>>, headers: HeaderMap, request: Request) -> Response {
    let Some((_, issuer)) = served(&app) else {
        return not_found();
    };
    let json = headers
        .get(CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|value| value.starts_with(JSON_TYPE));
    let parsed = if json {
        Json::<TokenRequest>::from_request(request, &())
            .await
            .map(|Json(form)| form)
            .ok()
    } else {
        Form::<TokenRequest>::from_request(request, &())
            .await
            .map(|Form(form)| form)
            .ok()
    };

    let result = match parsed {
        Some(form) => grant(&app, issuer, &headers, form).await,
        None => Err(TokenError {
            status: StatusCode::BAD_REQUEST,
            error: "invalid_request",
            description: "send a form-encoded token request with grant_type",
        }),
    };
    let (status, body) = match result {
        Ok(tokens) => (StatusCode::OK, tokens),
        Err(error) => (
            error.status,
            json!({ "error": error.error, "error_description": error.description }),
        ),
    };

    (status, [(CACHE_CONTROL, NO_STORE)], Json(body)).into_response()
}

async fn grant(
    app: &Arc<App>,
    issuer: &str,
    headers: &HeaderMap,
    form: TokenRequest,
) -> Result<Value, TokenError> {
    let resource = format!("{issuer}{MCP_PATH}");
    let client_id = form
        .client_id
        .clone()
        .or_else(|| basic_user(headers))
        .ok_or_else(invalid_client)?;
    let lookup = client_id.clone();
    let client = app
        .store
        .run(move |c| oauth::client(c, &lookup))
        .await
        .map_err(server_error)?
        .ok_or_else(invalid_client)?;

    match form.grant_type.as_str() {
        GRANT_CODE => {
            let code = form.code.ok_or_else(|| invalid_grant("code is missing"))?;
            let hash = sha256_hex(code.as_bytes());
            let taken = app
                .store
                .run(move |c| oauth::take_code(c, &hash, now_ms()))
                .await
                .map_err(server_error)?
                .ok_or_else(|| invalid_grant("the code is unknown, used or expired"))?;
            if taken.client_id != client.id
                || form.redirect_uri.as_deref() != Some(taken.redirect_uri.as_str())
            {
                return Err(invalid_grant(
                    "the code was issued to another client or redirect_uri",
                ));
            }
            if form.resource.as_deref() != Some(taken.resource.as_str()) {
                return Err(invalid_target());
            }
            let verifier = form
                .code_verifier
                .ok_or_else(|| invalid_grant("code_verifier is missing"))?;
            if URL_SAFE_NO_PAD.encode(&Sha256::digest(verifier.as_bytes())[..]) != taken.challenge {
                return Err(invalid_grant(
                    "code_verifier does not match the code_challenge",
                ));
            }

            let grant_id = Ulid::generate().to_string();
            let redirect_host = Url::parse(&taken.redirect_uri)
                .ok()
                .and_then(|url| url.host_str().map(str::to_string))
                .unwrap_or_default();
            let created = grant_id.clone();
            issue(app, grant_id, move |c| {
                oauth::insert_grant(c, &created, &client_id, &resource, &redirect_host, now_ms())
            })
            .await
        }
        GRANT_REFRESH => {
            let refresh = form
                .refresh_token
                .ok_or_else(|| invalid_grant("refresh_token is missing"))?;
            if form
                .resource
                .as_deref()
                .is_some_and(|asked| asked != resource)
            {
                return Err(invalid_target());
            }
            let hash = sha256_hex(refresh.as_bytes());
            let grant_id = app
                .store
                .run(move |c| oauth::use_refresh(c, &hash, &client_id, now_ms()))
                .await
                .map_err(server_error)?
                .ok_or_else(|| {
                    invalid_grant("the refresh token is unknown, expired or reused; connect again")
                })?;

            issue(app, grant_id, |_| Ok(())).await
        }
        _ => Err(TokenError {
            status: StatusCode::BAD_REQUEST,
            error: "unsupported_grant_type",
            description: "grant_type must be authorization_code or refresh_token",
        }),
    }
}

// `before` runs in the same store call, so a new grant never exists without its tokens.
async fn issue(
    app: &Arc<App>,
    grant_id: String,
    before: impl FnOnce(&Connection) -> Result<(), Error> + Send + 'static,
) -> Result<Value, TokenError> {
    let access = random_token();
    let refresh = random_token();
    let access_hash = sha256_hex(access.as_bytes());
    let refresh_hash = sha256_hex(refresh.as_bytes());

    app.store
        .run(move |c| {
            let now = now_ms();
            before(c)?;
            oauth::insert_tokens(
                c,
                &grant_id,
                (&access_hash, now + ACCESS_TTL_S * MS_PER_S),
                (&refresh_hash, now + REFRESH_TTL_MS),
            )
        })
        .await
        .map_err(server_error)?;

    Ok(json!({
        "access_token": access,
        "token_type": "Bearer",
        "expires_in": ACCESS_TTL_S,
        "refresh_token": refresh,
        "scope": SCOPE,
    }))
}

// Public clients may send client_id as the Basic username with an empty password.
fn basic_user(headers: &HeaderMap) -> Option<String> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let decoded = STANDARD.decode(value.strip_prefix(BASIC_PREFIX)?).ok()?;
    let credentials = String::from_utf8(decoded).ok()?;

    credentials
        .split_once(':')
        .map(|(user, _)| user.to_string())
}

fn invalid_client() -> TokenError {
    TokenError {
        status: StatusCode::UNAUTHORIZED,
        error: "invalid_client",
        description: "client_id is unknown; register the client again",
    }
}

fn invalid_grant(description: &'static str) -> TokenError {
    TokenError {
        status: StatusCode::BAD_REQUEST,
        error: "invalid_grant",
        description,
    }
}

fn invalid_target() -> TokenError {
    TokenError {
        status: StatusCode::BAD_REQUEST,
        error: "invalid_target",
        description: "resource must be this brr's MCP URL",
    }
}

fn server_error(error: Error) -> TokenError {
    tracing::error!(error = format!("{error:#}"), "oauth token request failed");

    TokenError {
        status: StatusCode::INTERNAL_SERVER_ERROR,
        error: "server_error",
        description: "brr could not store the grant; see the daemon log",
    }
}
