use crate::common;

use std::{net::SocketAddr, sync::Arc};

use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use brr_core::sha256_hex;
use brr_daemon::App;
use brr_store::oauth::{self, Client, REFRESH_REUSE_GRACE_MS};
use reqwest::{
    Response, StatusCode, Url,
    header::{
        ACCEPT, CACHE_CONTROL, CONTENT_SECURITY_POLICY, LOCATION, WWW_AUTHENTICATE, X_FRAME_OPTIONS,
    },
    redirect::Policy,
};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use test_case::test_case;

use common::{OPERATOR_KEY, keyed_app, listen_gated, post_as};

const PUBLIC_URL_ENV: &str = "BRR_SERVER__PUBLIC_URL";
const ISSUER: &str = "https://brr.example";
const RESOURCE: &str = "https://brr.example/mcp";
const TAILNET_URL: &str = "http://100.115.50.8:9898";
const REDIRECT_URI: &str = "http://127.0.0.1:1/callback";
const OTHER_PORT_REDIRECT_URI: &str = "http://127.0.0.1:5555/callback";
const FOREIGN_REDIRECT_URI: &str = "https://evil.example/callback";
const CLIENT_NAME: &str = "Test <agent>";
const ESCAPED_CLIENT_NAME: &str = "Test &lt;agent&gt;";
const STATE: &str = "a b&c";
const VERIFIER: &str = "a-verifier-of-at-least-43-characters-for-pkce-s256";
const SYSTEM_TOOLSET: &str = "?toolsets=system";
const MAX_CLIENTS: u32 = 1000;
const NO_STORE: &str = "no-store";
const CHALLENGE: &str = "Bearer resource_metadata=\"https://brr.example/.well-known/oauth-protected-resource/mcp\", scope=\"mcp\"";
const INVALID_TOKEN: &str = ", error=\"invalid_token\"";
const REALM_CHALLENGE: &str = "Bearer realm=\"brr\"";
const WRONG_KEY: &str = "Wrong operator key";
const LOOPBACK_WARNING: &str = "on the computer that runs the agent";
const UNREGISTERED: &str = "unregistered client";

struct Server {
    _dir: tempfile::TempDir,
    app: Arc<App>,
    addr: SocketAddr,
    http: reqwest::Client,
}

async fn server(public_url: &str) -> Server {
    let (dir, app) = keyed_app(&[(PUBLIC_URL_ENV, public_url)]).await;
    let addr = listen_gated(&app).await;
    let http = reqwest::Client::builder()
        .redirect(Policy::none())
        .build()
        .unwrap();

    Server {
        _dir: dir,
        app,
        addr,
        http,
    }
}

fn challenge() -> String {
    URL_SAFE_NO_PAD.encode(Sha256::digest(VERIFIER.as_bytes()))
}

impl Server {
    fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.addr)
    }

    async fn register(&self, redirect_uri: &str) -> String {
        let response = self
            .http
            .post(self.url("/oauth/register"))
            .json(&json!({ "redirect_uris": [redirect_uri], "client_name": CLIENT_NAME }))
            .send()
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::CREATED);
        let client: Value = response.json().await.unwrap();

        client["client_id"].as_str().unwrap().to_string()
    }

    fn authorize_query(&self, client_id: &str, redirect_uri: &str) -> Vec<(String, String)> {
        [
            ("response_type", "code"),
            ("client_id", client_id),
            ("redirect_uri", redirect_uri),
            ("code_challenge", challenge().as_str()),
            ("code_challenge_method", "S256"),
            ("resource", RESOURCE),
            ("state", STATE),
            ("scope", "mcp"),
        ]
        .iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
    }

    async fn consent_page(&self, query: &[(String, String)]) -> Response {
        self.http
            .get(self.url("/oauth/authorize"))
            .query(query)
            .send()
            .await
            .unwrap()
    }

    async fn decide(&self, query: &[(String, String)], form: &[(&str, &str)]) -> Response {
        self.http
            .post(self.url("/oauth/authorize"))
            .query(query)
            .form(form)
            .send()
            .await
            .unwrap()
    }

    async fn code(&self, client_id: &str) -> String {
        let query = self.authorize_query(client_id, REDIRECT_URI);
        let allowed = self
            .decide(&query, &[("decision", "allow"), ("key", OPERATOR_KEY)])
            .await;
        assert_eq!(allowed.status(), StatusCode::SEE_OTHER);

        location_pairs(&allowed)
            .into_iter()
            .find(|(name, _)| name == "code")
            .unwrap()
            .1
    }

    async fn token(&self, form: &[(&str, &str)]) -> Response {
        self.http
            .post(self.url("/oauth/token"))
            .form(form)
            .send()
            .await
            .unwrap()
    }

    async fn exchange(&self, client_id: &str, code: &str) -> Response {
        self.token(&[
            ("grant_type", "authorization_code"),
            ("client_id", client_id),
            ("code", code),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", VERIFIER),
            ("resource", RESOURCE),
        ])
        .await
    }

    async fn refresh(&self, client_id: &str, refresh_token: &str) -> Response {
        self.token(&[
            ("grant_type", "refresh_token"),
            ("client_id", client_id),
            ("refresh_token", refresh_token),
        ])
        .await
    }

    async fn tokens(&self, client_id: &str) -> Value {
        let code = self.code(client_id).await;

        self.exchange(client_id, &code).await.json().await.unwrap()
    }

    async fn mcp_status(&self, token: &str) -> StatusCode {
        post_as(
            self.addr,
            SYSTEM_TOOLSET,
            "tools/list",
            json!({}),
            Some(token),
        )
        .await
        .status()
    }
}

fn location_pairs(response: &Response) -> Vec<(String, String)> {
    let location = Url::parse(response.headers()[LOCATION].to_str().unwrap()).unwrap();

    location.query_pairs().into_owned().collect()
}

fn pair<'a>(pairs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    pairs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn header(response: &Response, name: reqwest::header::HeaderName) -> &str {
    response.headers()[name].to_str().unwrap()
}

#[tokio::test]
async fn oauth_client_reaches_mcp_with_pkce_and_resource() {
    let server = server(ISSUER).await;

    let metadata: Value = server
        .http
        .get(server.url("/.well-known/oauth-authorization-server"))
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(metadata["issuer"], ISSUER);
    assert_eq!(
        metadata["authorization_endpoint"],
        format!("{ISSUER}/oauth/authorize")
    );
    assert_eq!(
        metadata["code_challenge_methods_supported"],
        json!(["S256"])
    );
    assert_eq!(
        metadata["authorization_response_iss_parameter_supported"],
        true
    );
    for path in [
        "/.well-known/oauth-protected-resource",
        "/.well-known/oauth-protected-resource/mcp",
    ] {
        let resource: Value = server
            .http
            .get(server.url(path))
            .send()
            .await
            .unwrap()
            .json()
            .await
            .unwrap();
        assert_eq!(resource["resource"], RESOURCE);
        assert_eq!(resource["authorization_servers"], json!([ISSUER]));
    }

    let client_id = server.register(REDIRECT_URI).await;
    let query = server.authorize_query(&client_id, REDIRECT_URI);
    let page = server.consent_page(&query).await;
    assert_eq!(page.status(), StatusCode::OK);
    assert_eq!(header(&page, X_FRAME_OPTIONS), "DENY");
    assert_eq!(
        header(&page, CONTENT_SECURITY_POLICY),
        "frame-ancestors 'none'"
    );
    let html = page.text().await.unwrap();
    assert!(html.contains(ESCAPED_CLIENT_NAME));
    assert!(html.contains(REDIRECT_URI));
    assert!(html.contains(LOOPBACK_WARNING));
    assert!(html.contains("name=\"key\""));

    let allowed = server
        .decide(&query, &[("decision", "allow"), ("key", OPERATOR_KEY)])
        .await;
    assert_eq!(allowed.status(), StatusCode::SEE_OTHER);
    assert!(header(&allowed, LOCATION).starts_with(REDIRECT_URI));
    let pairs = location_pairs(&allowed);
    assert_eq!(pair(&pairs, "state"), Some(STATE));
    assert_eq!(pair(&pairs, "iss"), Some(ISSUER));
    let code = pair(&pairs, "code").unwrap();

    let exchanged = server.exchange(&client_id, code).await;
    assert_eq!(exchanged.status(), StatusCode::OK);
    assert_eq!(header(&exchanged, CACHE_CONTROL), NO_STORE);
    let tokens: Value = exchanged.json().await.unwrap();
    assert_eq!(tokens["token_type"], "Bearer");
    assert_eq!(tokens["expires_in"], 3600);
    assert_eq!(tokens["scope"], "mcp");
    let access = tokens["access_token"].as_str().unwrap();

    assert_eq!(server.mcp_status(access).await, StatusCode::OK);
    let rest = server
        .http
        .get(server.url("/v1/system/info"))
        .bearer_auth(access)
        .send()
        .await
        .unwrap();
    assert_eq!(rest.status(), StatusCode::UNAUTHORIZED);

    let refreshed = server
        .refresh(&client_id, tokens["refresh_token"].as_str().unwrap())
        .await;
    assert_eq!(refreshed.status(), StatusCode::OK);
    let refreshed: Value = refreshed.json().await.unwrap();
    assert_eq!(
        server
            .mcp_status(refreshed["access_token"].as_str().unwrap())
            .await,
        StatusCode::OK
    );

    let grants: Value = server
        .http
        .get(server.url("/v1/oauth/grants"))
        .bearer_auth(OPERATOR_KEY)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(grants["grants"][0]["client_name"], CLIENT_NAME);
    assert_eq!(grants["grants"][0]["redirect_host"], "127.0.0.1");
    assert!(grants["grants"][0]["last_used_at"].is_i64());
}

#[test_case("bad id!", REDIRECT_URI; "malformed client id")]
#[test_case("registered", FOREIGN_REDIRECT_URI; "unregistered redirect")]
#[test_case("registered", "http://localhost.evil.com/callback"; "lookalike loopback")]
#[tokio::test]
async fn bad_client_or_redirect_gets_a_page_not_a_redirect(client_id: &str, redirect_uri: &str) {
    let server = server(ISSUER).await;
    let registered = server.register(REDIRECT_URI).await;
    let client_id = if client_id == "registered" {
        registered.as_str()
    } else {
        client_id
    };
    let query = server.authorize_query(client_id, redirect_uri);

    let page = server.consent_page(&query).await;
    let allowed = server
        .decide(&query, &[("decision", "allow"), ("key", OPERATOR_KEY)])
        .await;

    for response in [page, allowed] {
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert!(response.headers().get(LOCATION).is_none());
    }
}

#[tokio::test]
async fn unknown_client_id_is_adopted_and_loopback_ports_may_differ() {
    let server = server(ISSUER).await;
    let client_id = server.register(REDIRECT_URI).await;

    let other_port = server
        .consent_page(&server.authorize_query(&client_id, OTHER_PORT_REDIRECT_URI))
        .await;
    let adopted = server
        .consent_page(&server.authorize_query("legacy-client_1", REDIRECT_URI))
        .await;

    assert_eq!(other_port.status(), StatusCode::OK);
    assert_eq!(adopted.status(), StatusCode::OK);
    assert!(adopted.text().await.unwrap().contains(UNREGISTERED));
}

#[test_case("code_challenge", None, "invalid_request"; "missing pkce")]
#[test_case("code_challenge_method", Some("plain"), "invalid_request"; "plain pkce")]
#[test_case("resource", None, "invalid_target"; "missing resource")]
#[test_case("resource", Some("https://other.example/mcp"), "invalid_target"; "wrong resource")]
#[test_case("response_type", Some("token"), "unsupported_response_type"; "implicit flow")]
#[tokio::test]
async fn bad_authorize_request_redirects_with_error_and_iss(
    name: &str,
    value: Option<&str>,
    error: &str,
) {
    let server = server(ISSUER).await;
    let client_id = server.register(REDIRECT_URI).await;
    let mut query = server.authorize_query(&client_id, REDIRECT_URI);
    query.retain(|(key, _)| key != name);
    if let Some(value) = value {
        query.push((name.to_string(), value.to_string()));
    }

    let response = server.consent_page(&query).await;

    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    let pairs = location_pairs(&response);
    assert_eq!(pair(&pairs, "error"), Some(error));
    assert_eq!(pair(&pairs, "state"), Some(STATE));
    assert_eq!(pair(&pairs, "iss"), Some(ISSUER));
}

#[tokio::test]
async fn deny_and_wrong_key_issue_no_code() {
    let server = server(ISSUER).await;
    let client_id = server.register(REDIRECT_URI).await;
    let query = server.authorize_query(&client_id, REDIRECT_URI);

    let denied = server.decide(&query, &[("decision", "deny")]).await;
    let wrong = server
        .decide(&query, &[("decision", "allow"), ("key", "not-the-key")])
        .await;

    assert_eq!(denied.status(), StatusCode::SEE_OTHER);
    let pairs = location_pairs(&denied);
    assert_eq!(pair(&pairs, "error"), Some("access_denied"));
    assert_eq!(pair(&pairs, "state"), Some(STATE));
    assert_eq!(pair(&pairs, "iss"), Some(ISSUER));
    assert_eq!(wrong.status(), StatusCode::UNAUTHORIZED);
    assert!(wrong.headers().get(LOCATION).is_none());
    assert_eq!(header(&wrong, X_FRAME_OPTIONS), "DENY");
    assert!(wrong.text().await.unwrap().contains(WRONG_KEY));
}

#[test_case("code_verifier", Some("another-verifier-of-at-least-43-characters-long"), "invalid_grant"; "wrong verifier")]
#[test_case("code_verifier", None, "invalid_grant"; "missing verifier")]
#[test_case("resource", None, "invalid_target"; "missing resource")]
#[test_case("resource", Some("https://other.example/mcp"), "invalid_target"; "wrong resource")]
#[test_case("redirect_uri", Some(OTHER_PORT_REDIRECT_URI), "invalid_grant"; "other redirect")]
#[tokio::test]
async fn bad_code_exchange_is_rejected_and_burns_the_code(
    name: &str,
    value: Option<&str>,
    error: &str,
) {
    let server = server(ISSUER).await;
    let client_id = server.register(REDIRECT_URI).await;
    let code = server.code(&client_id).await;
    let mut form = vec![
        ("grant_type", "authorization_code"),
        ("client_id", client_id.as_str()),
        ("code", code.as_str()),
        ("redirect_uri", REDIRECT_URI),
        ("code_verifier", VERIFIER),
        ("resource", RESOURCE),
    ];
    form.retain(|(key, _)| *key != name);
    if let Some(value) = value {
        form.push((name, value));
    }

    let rejected = server.token(&form).await;
    let retried = server.exchange(&client_id, &code).await;

    assert_eq!(rejected.status(), StatusCode::BAD_REQUEST);
    let body: Value = rejected.json().await.unwrap();
    assert_eq!(body["error"], error);
    assert_eq!(retried.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn code_is_single_use_expires_and_needs_a_known_client() {
    let server = server(ISSUER).await;
    let client_id = server.register(REDIRECT_URI).await;

    let code = server.code(&client_id).await;
    let unknown = server.exchange("unknown-client", &code).await;
    assert_eq!(unknown.status(), StatusCode::UNAUTHORIZED);
    let body: Value = unknown.json().await.unwrap();
    assert_eq!(body["error"], "invalid_client");

    let code = server.code(&client_id).await;
    let basic = server
        .http
        .post(server.url("/oauth/token"))
        .basic_auth(&client_id, Some(""))
        .form(&[
            ("grant_type", "authorization_code"),
            ("code", code.as_str()),
            ("redirect_uri", REDIRECT_URI),
            ("code_verifier", VERIFIER),
            ("resource", RESOURCE),
        ])
        .send()
        .await
        .unwrap();
    assert_eq!(basic.status(), StatusCode::OK);
    let reused = server.exchange(&client_id, &code).await;
    assert_eq!(reused.status(), StatusCode::BAD_REQUEST);

    let code = server.code(&client_id).await;
    server
        .app
        .store
        .run(|c| {
            c.execute("UPDATE oauth_code SET expires_at = 0", [])
                .unwrap();
            Ok(())
        })
        .await
        .unwrap();
    let expired = server.exchange(&client_id, &code).await;
    assert_eq!(expired.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_redemptions_of_one_code_have_one_winner() {
    let server = server(ISSUER).await;
    let client_id = server.register(REDIRECT_URI).await;
    let code = server.code(&client_id).await;

    let (first, second) = tokio::join!(
        server.exchange(&client_id, &code),
        server.exchange(&client_id, &code)
    );

    let wins = [first.status(), second.status()]
        .iter()
        .filter(|status| **status == StatusCode::OK)
        .count();
    assert_eq!(wins, 1);
}

#[tokio::test]
async fn refresh_reuse_within_grace_works_and_after_grace_revokes_the_grant() {
    let server = server(ISSUER).await;
    let client_id = server.register(REDIRECT_URI).await;
    let tokens = server.tokens(&client_id).await;
    let refresh = tokens["refresh_token"].as_str().unwrap();

    let first = server.refresh(&client_id, refresh).await;
    let retry = server.refresh(&client_id, refresh).await;
    assert_eq!(first.status(), StatusCode::OK);
    assert_eq!(retry.status(), StatusCode::OK);
    let latest: Value = retry.json().await.unwrap();

    let hash = sha256_hex(refresh.as_bytes());
    server
        .app
        .store
        .run(move |c| {
            c.execute(
                "UPDATE oauth_token SET used_at = used_at - ?1 - 1 WHERE hash = ?2",
                (REFRESH_REUSE_GRACE_MS, &hash),
            )
            .unwrap();
            Ok(())
        })
        .await
        .unwrap();
    let reused = server.refresh(&client_id, refresh).await;

    assert_eq!(reused.status(), StatusCode::BAD_REQUEST);
    let body: Value = reused.json().await.unwrap();
    assert_eq!(body["error"], "invalid_grant");
    assert_eq!(
        server
            .mcp_status(latest["access_token"].as_str().unwrap())
            .await,
        StatusCode::UNAUTHORIZED
    );
    let next = server
        .refresh(&client_id, latest["refresh_token"].as_str().unwrap())
        .await;
    assert_eq!(next.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn revoked_grant_loses_its_tokens() {
    let server = server(ISSUER).await;
    let client_id = server.register(REDIRECT_URI).await;
    let tokens = server.tokens(&client_id).await;
    let access = tokens["access_token"].as_str().unwrap();

    let revoked: Value = server
        .http
        .delete(server.url("/v1/oauth/grants/all"))
        .bearer_auth(OPERATOR_KEY)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    let response = post_as(
        server.addr,
        SYSTEM_TOOLSET,
        "tools/list",
        json!({}),
        Some(access),
    )
    .await;

    assert_eq!(revoked["revoked"], 1);
    assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        header(&response, WWW_AUTHENTICATE),
        format!("{CHALLENGE}{INVALID_TOKEN}")
    );
    let refreshed = server
        .refresh(&client_id, tokens["refresh_token"].as_str().unwrap())
        .await;
    assert_eq!(refreshed.status(), StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn registration_stops_at_the_client_cap() {
    let server = server(ISSUER).await;
    server
        .app
        .store
        .run(|c| {
            for n in 0..MAX_CLIENTS {
                let client = Client {
                    id: format!("seeded-{n}"),
                    name: UNREGISTERED.to_string(),
                    redirect_uris: vec![REDIRECT_URI.to_string()],
                };
                assert!(oauth::insert_client(c, &client, 0, MAX_CLIENTS)?);
            }
            Ok(())
        })
        .await
        .unwrap();

    let response = server
        .http
        .post(server.url("/oauth/register"))
        .json(&json!({ "redirect_uris": [REDIRECT_URI] }))
        .send()
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::TOO_MANY_REQUESTS);
    let body: Value = response.json().await.unwrap();
    assert_eq!(body["error"], "temporarily_unavailable");
}

#[test_case(None, CHALLENGE.to_string(); "no token")]
#[test_case(Some("not-a-token"), format!("{CHALLENGE}{INVALID_TOKEN}"); "bad token")]
#[tokio::test]
async fn mcp_failures_carry_the_oauth_challenge(token: Option<&str>, expected: String) {
    let server = server(ISSUER).await;

    let posted = post_as(server.addr, "", "tools/list", json!({}), token).await;
    let mut browsed = server
        .http
        .get(server.url("/mcp"))
        .header(ACCEPT, "text/html");
    if let Some(token) = token {
        browsed = browsed.bearer_auth(token);
    }
    let browsed = browsed.send().await.unwrap();

    for response in [posted, browsed] {
        assert_eq!(response.status(), StatusCode::UNAUTHORIZED);
        assert_eq!(header(&response, WWW_AUTHENTICATE), expected);
    }
}

#[tokio::test]
async fn http_public_url_serves_no_oauth_and_takes_the_operator_key() {
    let server = server(TAILNET_URL).await;

    let challenge = post_as(server.addr, "", "tools/list", json!({}), None).await;
    assert_eq!(challenge.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(header(&challenge, WWW_AUTHENTICATE), REALM_CHALLENGE);
    for path in [
        "/.well-known/oauth-authorization-server",
        "/.well-known/oauth-protected-resource/mcp",
    ] {
        let response = server.http.get(server.url(path)).send().await.unwrap();
        assert_eq!(response.status(), StatusCode::NOT_FOUND);
    }
    let register = server
        .http
        .post(server.url("/oauth/register"))
        .json(&json!({ "redirect_uris": [REDIRECT_URI] }))
        .send()
        .await
        .unwrap();
    assert_eq!(register.status(), StatusCode::NOT_FOUND);

    assert_eq!(server.mcp_status(OPERATOR_KEY).await, StatusCode::OK);
    let info: Value = server
        .http
        .get(server.url("/v1/system/info"))
        .bearer_auth(OPERATOR_KEY)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(
        info["auth"],
        json!({ "enabled": true, "oauth": false, "public_url": TAILNET_URL })
    );
    let cdp = server
        .http
        .get(server.url("/cdp"))
        .bearer_auth(OPERATOR_KEY)
        .send()
        .await
        .unwrap();
    assert_ne!(cdp.status(), StatusCode::UNAUTHORIZED);
}
