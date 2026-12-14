use crate::common;

use std::{
    io::Write,
    net::SocketAddr,
    sync::{Arc, Mutex},
};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use brr_core::Method;
use brr_daemon::{App, ops, remote::Remote, serve};
use brr_store::{
    Store,
    oauth::{self, Client, Code},
};
use reqwest::{
    StatusCode,
    header::{
        ACCEPT, CONNECTION, CONTENT_SECURITY_POLICY, COOKIE, LOCATION, ORIGIN, REFERRER_POLICY,
        SEC_WEBSOCKET_KEY, SEC_WEBSOCKET_VERSION, SET_COOKIE, UPGRADE, X_FRAME_OPTIONS,
    },
    redirect::Policy,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use test_case::test_case;
use tokio::{net::UnixStream, sync::oneshot};

use common::{
    OPERATOR_KEY, boot, keyed_app, listen_gated, paths, post_as, settled, write_operator_key,
};

const OTHER_KEY: &str = "YW5vdGhlci1vcGVyYXRvci1rZXktZm9yLXRlc3RzLTA";
const KEY_MODE: u32 = 0o600;
const EPHEMERAL_TCP: (&str, &str) = ("BRR_SERVER__BIND", "127.0.0.1:0");
const PUBLIC_URL_ENV: &str = "BRR_SERVER__PUBLIC_URL";
const EXTENSION_ID_ENV: &str = "BRR_SERVER__EXTENSION_ID";
const EXTENSION_ID: &str = "abcdefghijklmnopabcdefghijklmnop";
const OTHER_EXTENSION_ORIGIN: &str = "chrome-extension://ponmlkjihgfedcbaponmlkjihgfedcba";
const HTML: &str = "text/html,application/xhtml+xml";
const LOGIN_REDIRECT: &str = "/login?next=";
const UNAUTHORIZED: &str = "Unauthorized";
const SESSION_MAX_AGE: &str = "Max-Age=2592000";
const PLACEHOLDER: &str = "x";
const WS_KEY: &str = "dGhlIHNhbXBsZSBub25jZQ==";
const WS_VERSION: &str = "13";
const FOREIGN_ORIGIN: &str = "http://evil.example";
const NULL_ORIGIN: &str = "null";
const ONESHOT_ALIASES: [&str; 6] = ["screenshot", "pdf", "mhtml", "markdown", "content", "links"];
const MARKER_CLIENT: &str = "marker-client";
const MARKER_REDIRECT: &str = "http://127.0.0.1:1/callback";
const STARTUP_KEY_SHORT: &str = "too-short";

// Every route the daemon serves besides the registry ops; a new route belongs here too.
const ROUTES: [(&str, &str); 25] = [
    ("POST", "/v1/ops/settings.get"),
    ("POST", "/v1/profiles/import/raw"),
    ("POST", "/v1/profiles/x/export/raw"),
    ("GET", "/v1/events/stream"),
    ("POST", "/mcp"),
    ("GET", "/mcp"),
    ("DELETE", "/mcp"),
    ("POST", "/mcp/x"),
    ("GET", "/cdp"),
    ("GET", "/v1/tabs/x/screencast"),
    ("GET", "/v1/clients/x/presence"),
    ("GET", "/v1/extension-relay"),
    ("GET", "/v1/a/x"),
    ("GET", "/v1/artifacts/x/content"),
    ("GET", "/metrics"),
    ("GET", "/openapi.json"),
    ("GET", "/"),
    ("GET", "/settings"),
    ("GET", "/_app/missing.js"),
    ("POST", "/auth/logout"),
    ("HEAD", "/"),
    ("HEAD", "/v1/system/info"),
    ("OPTIONS", "/v1/system/info"),
    ("OPTIONS", "/mcp"),
    ("POST", "/v1/system/info"),
];

fn client() -> reqwest::Client {
    reqwest::Client::builder()
        .redirect(Policy::none())
        .build()
        .unwrap()
}

fn concrete(path: &str) -> String {
    path.split('/')
        .map(|segment| {
            if segment.starts_with('{') {
                PLACEHOLDER
            } else {
                segment
            }
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn every_route() -> Vec<(reqwest::Method, String)> {
    let mut routes: Vec<(reqwest::Method, String)> = ops::all()
        .iter()
        .map(|op| {
            let method = match op.spec.http.method {
                Method::Get => reqwest::Method::GET,
                Method::Post => reqwest::Method::POST,
                Method::Put => reqwest::Method::PUT,
                Method::Patch => reqwest::Method::PATCH,
                Method::Delete => reqwest::Method::DELETE,
            };

            (method, concrete(op.spec.http.path))
        })
        .collect();
    routes.extend(
        ONESHOT_ALIASES
            .iter()
            .map(|name| (reqwest::Method::GET, format!("/v1/{name}"))),
    );
    routes.extend(
        ROUTES
            .iter()
            .map(|(method, path)| (method.parse().unwrap(), path.to_string())),
    );

    routes
}

async fn login(addr: SocketAddr, key: &str) -> reqwest::Response {
    client()
        .post(format!("http://{addr}/auth/login"))
        .json(&json!({ "key": key }))
        .send()
        .await
        .unwrap()
}

async fn session(addr: SocketAddr) -> String {
    let response = login(addr, OPERATOR_KEY).await;
    assert_eq!(response.status(), StatusCode::NO_CONTENT);
    let cookie = response.headers()[SET_COOKIE].to_str().unwrap();

    cookie.split(';').next().unwrap().to_string()
}

#[tokio::test]
async fn every_route_needs_a_credential_over_tcp() {
    let (_dir, app) = keyed_app(&[]).await;
    let addr = listen_gated(&app).await;
    let http = client();

    for (method, path) in every_route() {
        let response = http
            .request(method.clone(), format!("http://{addr}{path}"))
            .send()
            .await
            .unwrap();
        assert_eq!(
            response.status(),
            StatusCode::UNAUTHORIZED,
            "{method} {path}"
        );
    }

    for path in ["/", "/settings", "/v1/system/info?a=b"] {
        let response = http
            .get(format!("http://{addr}{path}"))
            .header(ACCEPT, HTML)
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FOUND, "{path}");
        assert!(
            response.headers()[LOCATION]
                .to_str()
                .unwrap()
                .starts_with(LOGIN_REDIRECT)
        );
    }
    let html_mcp = http
        .get(format!("http://{addr}/mcp"))
        .header(ACCEPT, HTML)
        .send()
        .await
        .unwrap();
    assert_eq!(html_mcp.status(), StatusCode::UNAUTHORIZED);

    let body: Value = http
        .get(format!("http://{addr}/v1/system/info"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(body["code"], UNAUTHORIZED);
}

#[tokio::test]
async fn login_page_is_public_and_refuses_framing() {
    let (_dir, app) = keyed_app(&[]).await;
    let addr = listen_gated(&app).await;

    let page = client()
        .get(format!("http://{addr}/login"))
        .send()
        .await
        .unwrap();

    assert_ne!(page.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(page.headers()[X_FRAME_OPTIONS], "DENY");
    assert_eq!(
        page.headers()[CONTENT_SECURITY_POLICY],
        "frame-ancestors 'none'"
    );
    assert_eq!(page.headers()[REFERRER_POLICY], "same-origin");
}

#[tokio::test]
async fn theme_script_is_public_so_the_login_page_gets_its_theme() {
    let (_dir, app) = keyed_app(&[]).await;
    let addr = listen_gated(&app).await;

    let script = client()
        .get(format!("http://{addr}/theme.js"))
        .send()
        .await
        .unwrap();

    assert_ne!(script.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn login_sets_a_session_cookie_and_logout_clears_it() {
    let (_dir, app) = keyed_app(&[]).await;
    let addr = listen_gated(&app).await;
    let http = client();

    let wrong = login(addr, OTHER_KEY).await;
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
    assert!(wrong.headers().get(SET_COOKIE).is_none());
    let body: Value = wrong.json().await.unwrap();
    assert_eq!(body["code"], UNAUTHORIZED);

    let right = login(addr, OPERATOR_KEY).await;
    assert_eq!(right.status(), StatusCode::NO_CONTENT);
    let set_cookie = right.headers()[SET_COOKIE].to_str().unwrap();
    for attribute in ["HttpOnly", "SameSite=Lax", "Path=/", SESSION_MAX_AGE] {
        assert!(set_cookie.contains(attribute), "{set_cookie}");
    }
    assert!(!set_cookie.contains("Secure"));
    let cookie = set_cookie.split(';').next().unwrap();

    let info = http
        .get(format!("http://{addr}/v1/system/info"))
        .header(COOKIE, cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(info.status(), StatusCode::OK);
    let info: Value = info.json().await.unwrap();
    assert_eq!(
        info["auth"],
        json!({ "enabled": true, "oauth": false, "public_url": null })
    );

    let logout = http
        .post(format!("http://{addr}/auth/logout"))
        .header(COOKIE, cookie)
        .header(ORIGIN, format!("http://{addr}"))
        .send()
        .await
        .unwrap();
    assert_eq!(logout.status(), StatusCode::NO_CONTENT);
    assert!(
        logout.headers()[SET_COOKIE]
            .to_str()
            .unwrap()
            .contains("Max-Age=0")
    );
}

#[test_case(Some(FOREIGN_ORIGIN), StatusCode::FORBIDDEN; "foreign origin")]
#[test_case(None, StatusCode::FORBIDDEN; "missing origin")]
#[test_case(Some(NULL_ORIGIN), StatusCode::FORBIDDEN; "null origin")]
#[test_case(Some("same"), StatusCode::OK; "own origin")]
#[tokio::test]
async fn cookie_writes_need_the_own_origin(origin: Option<&str>, expected: StatusCode) {
    let (_dir, app) = keyed_app(&[]).await;
    let addr = listen_gated(&app).await;
    let cookie = session(addr).await;
    let own = format!("http://{addr}");
    let origin = origin.map(|origin| {
        if origin == "same" {
            own.as_str()
        } else {
            origin
        }
    });

    let mut write = client()
        .post(format!("http://{addr}/v1/ops/settings.get"))
        .header(COOKIE, &cookie)
        .json(&json!({}));
    let mut upgrade = client()
        .get(format!("http://{addr}/v1/clients/x/presence"))
        .header(COOKIE, &cookie)
        .header(UPGRADE, "websocket")
        .header(CONNECTION, "Upgrade")
        .header(SEC_WEBSOCKET_KEY, WS_KEY)
        .header(SEC_WEBSOCKET_VERSION, WS_VERSION);
    if let Some(origin) = origin {
        write = write.header(ORIGIN, origin);
        upgrade = upgrade.header(ORIGIN, origin);
    }
    let write = write.send().await.unwrap();
    let upgrade = upgrade.send().await.unwrap();

    assert_eq!(write.status(), expected);
    if expected == StatusCode::FORBIDDEN {
        assert_eq!(upgrade.status(), StatusCode::FORBIDDEN);
    } else {
        assert_ne!(upgrade.status(), StatusCode::FORBIDDEN);
        assert_ne!(upgrade.status(), StatusCode::UNAUTHORIZED);
    }
}

#[tokio::test]
async fn bearer_needs_no_origin() {
    let (_dir, app) = keyed_app(&[]).await;
    let addr = listen_gated(&app).await;

    let write = client()
        .post(format!("http://{addr}/v1/ops/settings.get"))
        .bearer_auth(OPERATOR_KEY)
        .json(&json!({}))
        .send()
        .await
        .unwrap();
    let mcp = post_as(addr, "", "tools/list", json!({}), Some(OPERATOR_KEY)).await;
    let wrong = client()
        .get(format!("http://{addr}/v1/system/info"))
        .bearer_auth(OTHER_KEY)
        .send()
        .await
        .unwrap();

    assert_eq!(write.status(), StatusCode::OK);
    assert_eq!(mcp.status(), StatusCode::OK);
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
}

#[test_case(Some(EXTENSION_ID), "chrome-extension://abcdefghijklmnopabcdefghijklmnop", false; "pinned extension")]
#[test_case(Some(EXTENSION_ID), OTHER_EXTENSION_ORIGIN, true; "other extension")]
#[test_case(None, "chrome-extension://abcdefghijklmnopabcdefghijklmnop", true; "no extension configured")]
#[tokio::test]
async fn relay_takes_only_the_pinned_extension(
    extension_id: Option<&str>,
    origin: &str,
    denied: bool,
) {
    let env: Vec<(&str, &str)> = extension_id
        .map(|id| (EXTENSION_ID_ENV, id))
        .into_iter()
        .collect();
    let (_dir, app) = keyed_app(&env).await;
    let addr = listen_gated(&app).await;

    let response = client()
        .get(format!("http://{addr}/v1/extension-relay"))
        .header(ORIGIN, origin)
        .send()
        .await
        .unwrap();

    assert_eq!(response.status() == StatusCode::UNAUTHORIZED, denied);
}

#[tokio::test]
async fn unix_socket_needs_no_credential() {
    let dir = tempfile::tempdir().unwrap();
    write_operator_key(dir.path(), OPERATOR_KEY, KEY_MODE);
    let app: Arc<App> = App::start(boot(dir.path(), &[EPHEMERAL_TCP]))
        .await
        .unwrap();
    let socket = app.paths.socket(&app.settings());
    let (stop, stopped) = oneshot::channel::<()>();
    let server = tokio::spawn(serve(Arc::clone(&app), async {
        let _ = stopped.await;
    }));
    settled(async || UnixStream::connect(&socket).await.is_ok()).await;

    let settings = Remote::new(&socket)
        .unwrap()
        .call("settings.get", &json!({}), None)
        .await
        .unwrap();
    let info = reqwest::Client::builder()
        .unix_socket(socket.as_path())
        .build()
        .unwrap()
        .get("http://brr/v1/system/info")
        .send()
        .await
        .unwrap();

    assert!(settings["settings"].is_object());
    assert_eq!(info.status(), StatusCode::OK);
    stop.send(()).unwrap();
    server.await.unwrap().unwrap();
}

#[test_case(OPERATOR_KEY, 0o644, &[], "chmod 600"; "readable by others")]
#[test_case(STARTUP_KEY_SHORT, KEY_MODE, &[], "43-character"; "short key")]
#[test_case("", 0, &[(PUBLIC_URL_ENV, "https://brr.example")], "operator.key missing"; "public url without a key")]
#[test_case(OPERATOR_KEY, KEY_MODE, &[(PUBLIC_URL_ENV, "https://brr.example/brr")], "scheme://host"; "public url with a path")]
#[tokio::test]
async fn daemon_refuses_to_start(key: &str, mode: u32, env: &[(&str, &str)], message: &str) {
    let dir = tempfile::tempdir().unwrap();
    if !key.is_empty() {
        write_operator_key(dir.path(), key, mode);
    }

    let Err(error) = App::start(boot(dir.path(), env)).await else {
        panic!("the daemon started");
    };

    assert!(error.to_string().contains(message), "{error}");
}

#[tokio::test]
async fn key_rotation_ends_grants_and_sessions() {
    let dir = tempfile::tempdir().unwrap();
    let store = Store::open(&paths(dir.path()).db_file()).unwrap();
    store
        .run(|c| {
            oauth::rotate(c, "fingerprint of an earlier key")?;
            let client = Client {
                id: MARKER_CLIENT.to_string(),
                name: MARKER_CLIENT.to_string(),
                redirect_uris: vec![MARKER_REDIRECT.to_string()],
            };
            oauth::insert_client(c, &client, 0, 1)?;
            oauth::insert_grant(c, "grant", MARKER_CLIENT, "resource", "127.0.0.1", 0)?;
            oauth::insert_tokens(c, "grant", ("access", i64::MAX), ("refresh", i64::MAX))?;
            let code = Code {
                client_id: MARKER_CLIENT.to_string(),
                redirect_uri: MARKER_REDIRECT.to_string(),
                challenge: "challenge".to_string(),
                resource: "resource".to_string(),
            };
            oauth::insert_code(c, "code", &code, i64::MAX)
        })
        .await
        .unwrap();
    drop(store);
    write_operator_key(dir.path(), OPERATOR_KEY, KEY_MODE);

    let app = App::start(boot(dir.path(), &[])).await.unwrap();

    let counts = app
        .store
        .run(|c| {
            let count = |sql: &str| -> i64 { c.query_row(sql, [], |row| row.get(0)).unwrap() };
            Ok([
                count("SELECT count(*) FROM oauth_client"),
                count("SELECT count(*) FROM oauth_grant"),
                count("SELECT count(*) FROM oauth_token"),
                count("SELECT count(*) FROM oauth_code"),
            ])
        })
        .await
        .unwrap();
    assert_eq!(counts, [1, 0, 0, 0]);
    let rotated: String = app
        .store
        .run(|c| {
            Ok(c.query_row(
                "SELECT data FROM event WHERE kind = 'auth.key_rotated'",
                [],
                |row| row.get(0),
            )
            .unwrap())
        })
        .await
        .unwrap();
    assert_eq!(
        serde_json::from_str::<Value>(&rotated).unwrap(),
        json!({ "revoked_grants": 1 })
    );

    let other = tempfile::tempdir().unwrap();
    write_operator_key(other.path(), OTHER_KEY, KEY_MODE);
    let rotated_app = App::start(boot(other.path(), &[])).await.unwrap();
    let addr = listen_gated(&app).await;
    let rotated_addr = listen_gated(&rotated_app).await;
    let cookie = session(addr).await;
    let rejected = client()
        .get(format!("http://{rotated_addr}/v1/system/info"))
        .header(COOKIE, cookie)
        .send()
        .await
        .unwrap();
    assert_eq!(rejected.status(), StatusCode::UNAUTHORIZED);
}

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Write for Captured {
    fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
        self.0.lock().unwrap().extend_from_slice(bytes);

        Ok(bytes.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

// Current-thread runtime: the server tasks log on this thread, where the capture is installed.
#[tokio::test(flavor = "current_thread")]
async fn secrets_never_reach_logs_events_or_the_mcp_call_log() {
    let captured = Captured::default();
    let writer = captured.clone();
    let _guard = tracing::subscriber::set_default(
        tracing_subscriber::fmt()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(move || writer.clone())
            .finish(),
    );
    let (_dir, app) = keyed_app(&[(PUBLIC_URL_ENV, "https://brr.example")]).await;
    let addr = listen_gated(&app).await;
    let http = client();
    let cookie = session(addr).await;

    let registered: Value = http
        .post(format!("http://{addr}/oauth/register"))
        .json(&json!({ "redirect_uris": [MARKER_REDIRECT] }))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let client_id = registered["client_id"].as_str().unwrap();
    let challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(OTHER_KEY.as_bytes()));
    let allowed = http
        .post(format!("http://{addr}/oauth/authorize"))
        .query(&[
            ("response_type", "code"),
            ("client_id", client_id),
            ("redirect_uri", MARKER_REDIRECT),
            ("code_challenge", challenge.as_str()),
            ("code_challenge_method", "S256"),
            ("resource", "https://brr.example/mcp"),
        ])
        .form(&[("decision", "allow"), ("key", OPERATOR_KEY)])
        .send()
        .await
        .unwrap();
    let location = reqwest::Url::parse(allowed.headers()[LOCATION].to_str().unwrap()).unwrap();
    let code = location
        .query_pairs()
        .find(|(name, _)| name == "code")
        .unwrap()
        .1
        .into_owned();
    let tokens: Value = http
        .post(format!("http://{addr}/oauth/token"))
        .form(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code.as_str()),
            ("redirect_uri", MARKER_REDIRECT),
            ("code_verifier", OTHER_KEY),
            ("resource", "https://brr.example/mcp"),
        ])
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let access = tokens["access_token"].as_str().unwrap();
    let refresh = tokens["refresh_token"].as_str().unwrap();
    let call = post_as(
        addr,
        "?toolsets=system",
        "tools/call",
        json!({ "name": "system_doctor", "arguments": {} }),
        Some(access),
    )
    .await;
    assert_eq!(call.status(), StatusCode::OK);
    let info = http
        .get(format!("http://{addr}/v1/system/info"))
        .header(COOKIE, &cookie)
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    let settings = http
        .post(format!("http://{addr}/v1/ops/settings.get"))
        .bearer_auth(OPERATOR_KEY)
        .json(&json!({}))
        .send()
        .await
        .unwrap()
        .text()
        .await
        .unwrap();
    settled(async || {
        app.store
            .run(|c| {
                Ok(c.query_row("SELECT count(*) FROM mcp_call", [], |row| {
                    row.get::<_, i64>(0)
                })
                .unwrap())
            })
            .await
            .unwrap()
            > 0
    })
    .await;

    let stored = app
        .store
        .run(|c| {
            let all = |sql: &str| -> String {
                c.query_row(sql, [], |row| row.get::<_, Option<String>>(0))
                    .unwrap()
                    .unwrap_or_default()
            };
            Ok(format!(
                "{}{}",
                all("SELECT group_concat(data) FROM event"),
                all("SELECT group_concat(args || coalesce(result, '')) FROM mcp_call"),
            ))
        })
        .await
        .unwrap();
    let logged = String::from_utf8(captured.0.lock().unwrap().clone()).unwrap();
    let session_value = cookie.split_once('=').unwrap().1;
    for marker in [OPERATOR_KEY, session_value, code.as_str(), access, refresh] {
        assert!(!logged.contains(marker), "log holds {marker}");
        assert!(!stored.contains(marker), "store holds {marker}");
        assert!(!info.contains(marker), "system info holds {marker}");
        assert!(!settings.contains(marker), "settings hold {marker}");
    }
}
