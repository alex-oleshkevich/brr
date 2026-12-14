use std::{fs, io, os::unix::fs::MetadataExt, path::Path, sync::Arc};

use axum::{
    Json, Router,
    extract::{Request, State},
    http::{
        HeaderMap, HeaderValue, Method, StatusCode,
        header::{
            ACCEPT, AUTHORIZATION, CONTENT_SECURITY_POLICY, COOKIE, HOST, LOCATION, ORIGIN,
            REFERRER_POLICY, SET_COOKIE, UPGRADE, WWW_AUTHENTICATE, X_FRAME_OPTIONS,
        },
        request::Parts,
    },
    middleware::Next,
    response::{IntoResponse, Response},
    routing::{get, post},
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use brr_core::{Error, ErrorBody, EventData, Paths, Settings, now_ms, sha256_hex};
use brr_store::{Store, oauth};
use hmac::{Hmac, KeyInit, Mac};
use reqwest::Url;
use serde::Deserialize;
use serde_json::json;
use sha2::Sha256;
use zeroize::Zeroizing;

use super::{
    oauth::{
        AUTHORIZATION_SERVER_PATH, AUTHORIZE_PATH, MCP_PATH, PROTECTED_MCP_PATH,
        PROTECTED_RESOURCE_PATH, REGISTER_PATH, TOKEN_PATH,
    },
    ops::ApiError,
    relay, ui,
};
use crate::{app::App, internal, services::events::EventBus};

const KEY_LEN: usize = 43;
const KEY_OTHERS_MODE: u32 = 0o077;
const VERIFY_LABEL: &[u8] = b"brr operator key v1";
const SESSION_LABEL: &[u8] = b"brr session v1";
const SESSION_COOKIE: &str = "brr_session";
const SESSION_MAX_AGE_S: i64 = 30 * 24 * 60 * 60;
pub const MS_PER_S: i64 = 1000;
const LOGIN_PATH: &str = "/login";
const LOGIN_API_PATH: &str = "/auth/login";
const LOGOUT_PATH: &str = "/auth/logout";
const FAVICON_PATH: &str = "/favicon.png";
const THEME_PATH: &str = "/theme.js";
const ASSETS_PREFIX: &str = "/_app/";
const ARTIFACT_PREFIX: &str = "/v1/a/";
const MCP_PREFIX: &str = "/mcp/";
const BEARER_PREFIX: &str = "Bearer ";
const HTML: &str = "text/html";
const WEBSOCKET: &str = "websocket";
const NULL_ORIGIN: &str = "null";
const HTTPS_PREFIX: &str = "https://";
const HTTPS_SCHEME: &str = "https";
const ORIGIN_SCHEMES: [&str; 2] = ["http", HTTPS_SCHEME];
const LOCAL_HOSTS: [&str; 2] = ["localhost", "127.0.0.1"];
const MISSING_KEY: &str = "operator.key missing; brr will not serve a public URL without it";
const INVALID_TOKEN_PARAM: &str = ", error=\"invalid_token\"";
const REALM_CHALLENGE: &str = "Bearer realm=\"brr\"";
const KEY_FORMAT_HELP: &str = "must hold one 43-character base64url key; create it with `head -c 32 /dev/urandom | basenc --base64url | tr -d = > operator.key`";
const PUBLIC_URL_HELP: &str =
    "must be scheme://host[:port] with no path, query or user, for example https://brr.example.com";
const MCP_BEARER_HELP: &str = "send Authorization: Bearer <operator key>";
const CROSS_ORIGIN: &str =
    "cross-origin request refused; use the brr web UI or send Authorization: Bearer";
const FRAME_DENY: &str = "DENY";
const NO_FRAME_ANCESTORS: &str = "frame-ancestors 'none'";
const SAME_ORIGIN: &str = "same-origin";
// Only the query is used: Url builds the encoded `next` parameter.
const LOGIN_URL: &str = "http://brr/login";
const PUBLIC: [(Method, &str); 11] = [
    (Method::GET, LOGIN_PATH),
    (Method::GET, FAVICON_PATH),
    (Method::GET, THEME_PATH),
    (Method::POST, LOGIN_API_PATH),
    (Method::GET, AUTHORIZATION_SERVER_PATH),
    (Method::GET, PROTECTED_RESOURCE_PATH),
    (Method::GET, PROTECTED_MCP_PATH),
    (Method::POST, REGISTER_PATH),
    (Method::GET, AUTHORIZE_PATH),
    // Allow checks the session or the key in the form itself.
    (Method::POST, AUTHORIZE_PATH),
    (Method::POST, TOKEN_PATH),
];

// The operator key itself is never kept: only MACs derived from it.
pub struct Auth {
    verify_tag: [u8; 32],
    session_key: [u8; 32],
    origin: Option<String>,
    oauth: bool,
    extension_id: Option<String>,
}

#[derive(Deserialize)]
struct Login {
    key: String,
}

pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route(LOGIN_PATH, get(login_page))
        .route(LOGIN_API_PATH, post(login))
        .route(LOGOUT_PATH, post(logout))
}

impl Auth {
    pub fn load(paths: &Paths, settings: &Settings) -> Result<Option<Auth>, Error> {
        let public = settings
            .server
            .public_url
            .as_deref()
            .map(public_origin)
            .transpose()?;
        let file = paths.operator_key_file();

        let metadata = match fs::metadata(&file) {
            Ok(metadata) => metadata,
            Err(e) if e.kind() == io::ErrorKind::NotFound && public.is_none() => return Ok(None),
            Err(e) if e.kind() == io::ErrorKind::NotFound => {
                return Err(key_error(&file, MISSING_KEY.to_string()));
            }
            Err(e) => return Err(key_error(&file, e.to_string())),
        };
        if metadata.mode() & KEY_OTHERS_MODE != 0 {
            return Err(key_error(
                &file,
                format!(
                    "others can read it; run chmod 600 {} and start brr again",
                    file.display()
                ),
            ));
        }

        let text =
            Zeroizing::new(fs::read_to_string(&file).map_err(|e| key_error(&file, e.to_string()))?);
        let key = text.strip_suffix('\n').unwrap_or(text.as_str());
        let base64url = key
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if key.len() != KEY_LEN || !base64url {
            return Err(key_error(&file, KEY_FORMAT_HELP.to_string()));
        }

        let (origin, oauth) = match public {
            Some((origin, oauth)) => (Some(origin), oauth),
            None => (None, false),
        };

        Ok(Some(Auth {
            verify_tag: mac(VERIFY_LABEL, key.as_bytes())?,
            session_key: mac(key.as_bytes(), SESSION_LABEL)?,
            origin,
            oauth,
            extension_id: settings.server.extension_id.clone(),
        }))
    }

    // A new key ends every grant, so whoever had the old key loses what it gave them.
    pub async fn check_rotation(&self, store: &Store, events: &EventBus) -> Result<(), Error> {
        let fingerprint = sha256_hex(&self.verify_tag);
        let rotated = store.run(move |c| oauth::rotate(c, &fingerprint)).await?;

        if let Some(revoked_grants) = rotated {
            tracing::info!(revoked_grants, "operator key rotated");
            events
                .publish(EventData::AuthKeyRotated { revoked_grants })
                .await?;
        }

        Ok(())
    }

    pub fn public_url(&self) -> Option<&str> {
        self.origin.as_deref()
    }

    // The issuer, when OAuth is served: a public URL over https or on this machine.
    pub fn oauth_issuer(&self) -> Option<&str> {
        self.origin.as_deref().filter(|_| self.oauth)
    }

    pub fn is_key(&self, candidate: &str) -> bool {
        hmac(VERIFY_LABEL).is_ok_and(|mut check| {
            check.update(candidate.as_bytes());
            check.verify_slice(&self.verify_tag).is_ok()
        })
    }

    pub fn signed_in(&self, headers: &HeaderMap) -> bool {
        headers
            .get_all(COOKIE)
            .iter()
            .filter_map(|value| value.to_str().ok())
            .flat_map(|value| value.split(';'))
            .filter_map(|pair| pair.trim().strip_prefix(SESSION_COOKIE)?.strip_prefix('='))
            .any(|value| self.is_session(value))
    }

    // The CSRF rule for cookie requests: the Origin is the public URL's or the Host's own.
    pub fn same_origin(&self, headers: &HeaderMap) -> bool {
        let header = |name| {
            headers
                .get(name)
                .and_then(|value: &HeaderValue| value.to_str().ok())
        };
        let Some(origin) = header(ORIGIN).filter(|origin| *origin != NULL_ORIGIN) else {
            return false;
        };
        if self.origin.as_deref() == Some(origin) {
            return true;
        }

        origin
            .split_once("://")
            .is_some_and(|(_, authority)| Some(authority) == header(HOST))
    }

    fn is_session(&self, value: &str) -> bool {
        let Some((expiry, tag)) = value.split_once('.') else {
            return false;
        };
        let Ok(expires_at) = expiry.parse::<i64>() else {
            return false;
        };
        let Ok(tag) = URL_SAFE_NO_PAD.decode(tag) else {
            return false;
        };

        expires_at > now_ms() / MS_PER_S
            && hmac(&self.session_key).is_ok_and(|mut check| {
                check.update(expiry.as_bytes());
                check.verify_slice(&tag).is_ok()
            })
    }

    fn session_cookie(&self) -> Result<String, Error> {
        let expiry = (now_ms() / MS_PER_S + SESSION_MAX_AGE_S).to_string();
        let tag = mac(&self.session_key, expiry.as_bytes())?;

        Ok(self.cookie(
            &format!("{expiry}.{}", URL_SAFE_NO_PAD.encode(tag)),
            SESSION_MAX_AGE_S,
        ))
    }

    fn cookie(&self, value: &str, max_age_s: i64) -> String {
        let secure = self
            .origin
            .as_deref()
            .is_some_and(|origin| origin.starts_with(HTTPS_PREFIX));
        let secure = if secure { "; Secure" } else { "" };

        format!(
            "{SESSION_COOKIE}={value}; HttpOnly; SameSite=Lax; Path=/; Max-Age={max_age_s}{secure}"
        )
    }
}

fn public_origin(public_url: &str) -> Result<(String, bool), Error> {
    let url = Url::parse(public_url)
        .ok()
        .filter(|url| {
            ORIGIN_SCHEMES.contains(&url.scheme())
                && url.host_str().is_some()
                && url.path() == "/"
                && url.query().is_none()
                && url.fragment().is_none()
                && url.username().is_empty()
                && url.password().is_none()
        })
        .ok_or_else(|| Error::InvalidArgument {
            field: "server.public_url".to_string(),
            message: PUBLIC_URL_HELP.to_string(),
        })?;
    let local = url
        .host_str()
        .is_some_and(|host| LOCAL_HOSTS.contains(&host));

    Ok((
        url.origin().ascii_serialization(),
        url.scheme() == HTTPS_SCHEME || local,
    ))
}

fn key_error(file: &Path, message: String) -> Error {
    Error::InvalidArgument {
        field: file.display().to_string(),
        message,
    }
}

fn hmac(key: &[u8]) -> Result<Hmac<Sha256>, Error> {
    <Hmac<Sha256> as KeyInit>::new_from_slice(key).map_err(internal)
}

fn mac(key: &[u8], message: &[u8]) -> Result<[u8; 32], Error> {
    let mut keyed = hmac(key)?;
    keyed.update(message);
    let mut tag = [0; 32];
    tag.copy_from_slice(&keyed.finalize().into_bytes());

    Ok(tag)
}

// Only on TCP: the unix socket is the user's own (mode 0600). Default deny, every method included.
pub async fn gate(State(app): State<Arc<App>>, request: Request, next: Next) -> Response {
    let Some(auth) = &app.auth else {
        return next.run(request).await;
    };
    let (parts, body) = request.into_parts();

    match check(&app, auth, &parts).await {
        None => next.run(Request::from_parts(parts, body)).await,
        Some(denied) => denied,
    }
}

async fn check(app: &Arc<App>, auth: &Auth, parts: &Parts) -> Option<Response> {
    let (method, path, headers) = (&parts.method, parts.uri.path(), &parts.headers);
    let public = PUBLIC
        .iter()
        .any(|(public_method, public_path)| method == public_method && path == *public_path);
    let asset = method == Method::GET && path.starts_with(ASSETS_PREFIX) && ui::is_asset(path);
    let pinned_relay =
        path == relay::RELAY_PATH && relay::pinned(headers, auth.extension_id.as_deref());
    if public || asset || pinned_relay {
        return None;
    }

    let mcp = path == MCP_PATH || path.starts_with(MCP_PREFIX);
    if let Some(token) = bearer(headers) {
        if auth.is_key(token) {
            return None;
        }
        let oauth_route = mcp || (method == Method::GET && path.starts_with(ARTIFACT_PREFIX));
        if oauth_route && access_granted(app, auth, token).await {
            return None;
        }

        return Some(denied(auth, parts, mcp, true));
    }

    if auth.signed_in(headers) {
        let writes = method != Method::GET && method != Method::HEAD;
        let websocket = headers
            .get(UPGRADE)
            .and_then(|value| value.to_str().ok())
            .is_some_and(|value| value.eq_ignore_ascii_case(WEBSOCKET));
        if (writes || websocket) && !auth.same_origin(headers) {
            return Some((StatusCode::FORBIDDEN, CROSS_ORIGIN).into_response());
        }

        return None;
    }

    Some(denied(auth, parts, mcp, false))
}

fn bearer(headers: &HeaderMap) -> Option<&str> {
    let value = headers.get(AUTHORIZATION)?.to_str().ok()?;
    let (scheme, token) = value.split_at_checked(BEARER_PREFIX.len())?;

    scheme
        .eq_ignore_ascii_case(BEARER_PREFIX)
        .then(|| token.trim())
}

async fn access_granted(app: &Arc<App>, auth: &Auth, token: &str) -> bool {
    let Some(issuer) = auth.oauth_issuer() else {
        return false;
    };
    let hash = sha256_hex(token.as_bytes());
    let resource = format!("{issuer}{MCP_PATH}");

    match app
        .store
        .run(move |c| oauth::use_access(c, &hash, &resource, now_ms()))
        .await
    {
        Ok(granted) => granted,
        Err(error) => {
            tracing::warn!(error = format!("{error:#}"), "access token check failed");
            false
        }
    }
}

fn denied(auth: &Auth, parts: &Parts, mcp: bool, token_sent: bool) -> Response {
    if mcp {
        return mcp_challenge(auth, token_sent);
    }

    let html = parts
        .headers
        .get(ACCEPT)
        .and_then(|value| value.to_str().ok())
        .is_some_and(|accept| accept.contains(HTML));
    if parts.method == Method::GET && html {
        let next = parts
            .uri
            .path_and_query()
            .map_or(parts.uri.path(), |path| path.as_str());
        let location = Url::parse_with_params(LOGIN_URL, [("next", next)])
            .ok()
            .and_then(|url| url.query().map(|query| format!("{LOGIN_PATH}?{query}")))
            .unwrap_or_else(|| LOGIN_PATH.to_string());

        return (StatusCode::FOUND, [(LOCATION, location)]).into_response();
    }

    ApiError(Error::Unauthorized).into_response()
}

// MCP clients start OAuth only from this 401 and its WWW-Authenticate, whatever they Accept.
fn mcp_challenge(auth: &Auth, token_sent: bool) -> Response {
    let (challenge, message) = match auth.oauth_issuer() {
        Some(issuer) => {
            let error = if token_sent { INVALID_TOKEN_PARAM } else { "" };
            (
                format!(
                    "Bearer resource_metadata=\"{issuer}{PROTECTED_MCP_PATH}\", scope=\"mcp\"{error}"
                ),
                Error::Unauthorized.to_string(),
            )
        }
        None => (REALM_CHALLENGE.to_string(), MCP_BEARER_HELP.to_string()),
    };
    let body = ErrorBody {
        code: Error::Unauthorized.code().to_string(),
        message,
        details: json!({}),
    };

    (
        StatusCode::UNAUTHORIZED,
        [(WWW_AUTHENTICATE, challenge)],
        Json(body),
    )
        .into_response()
}

pub fn deny_framing(headers: &mut HeaderMap) {
    headers.insert(X_FRAME_OPTIONS, HeaderValue::from_static(FRAME_DENY));
    headers.insert(
        CONTENT_SECURITY_POLICY,
        HeaderValue::from_static(NO_FRAME_ANCESTORS),
    );
    headers.insert(REFERRER_POLICY, HeaderValue::from_static(SAME_ORIGIN));
}

async fn login_page() -> Response {
    let mut page = ui::serve(LOGIN_PATH);
    deny_framing(page.headers_mut());

    page
}

async fn login(
    State(app): State<Arc<App>>,
    Json(login): Json<Login>,
) -> Result<Response, ApiError> {
    let auth = app.auth.as_ref().ok_or_else(no_route)?;
    if !auth.is_key(&login.key) {
        return Err(Error::Unauthorized.into());
    }

    Ok((
        StatusCode::NO_CONTENT,
        [(SET_COOKIE, auth.session_cookie()?)],
    )
        .into_response())
}

async fn logout(State(app): State<Arc<App>>) -> Result<Response, ApiError> {
    let auth = app.auth.as_ref().ok_or_else(no_route)?;

    Ok((StatusCode::NO_CONTENT, [(SET_COOKIE, auth.cookie("", 0))]).into_response())
}

pub fn no_route() -> Error {
    Error::NotFound {
        what: "route".to_string(),
    }
}
