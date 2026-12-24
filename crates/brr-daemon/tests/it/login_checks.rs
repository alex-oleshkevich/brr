#![allow(clippy::unwrap_used, clippy::disallowed_macros)]

use crate::common;

use std::{collections::HashMap, sync::Arc, time::Duration};

use axum::{
    Form, Router,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
    routing::{get, post},
};
use brr_core::{Error, IdleOverrides, Instance, InstanceId, Page as Paging, Tab, TabId};
use brr_daemon::{App, CallClient, ops};
use brr_store::event;
use serde_json::{Value, json};

use common::{KillOnDrop, add_profile, chrome_app, ctx};

const PROFILE: &str = "p";
const USERNAME: &str = "u1";
const PASSWORD: &str = "S3cret-pw-9";
const START_PAGE: &str = "data:text/html,<p>start</p>";
const COOKIE: &str = "session=ok";
const EXPECT_TEXT: &str = "Logged in as";
const CHECK_RESULT: &str = "login.check_result";
const RESULT_TIMEOUT: Duration = Duration::from_secs(30);
const POLL: Duration = Duration::from_millis(100);

const LOGIN_FORM: &str = "<form method=post action=/signin><input id=u name=username><input id=p type=password name=password><button type=submit>Sign in</button></form>";
// What a site shows right after signing in: a change-password form and the account banner.
// The element appears after the load event, as on a page that renders client-side.
const LATE_PAGE: &str = "<script>addEventListener('load', () => setTimeout(() => { document.body.innerHTML = '<h1 id=late>Hi</h1>'; }, 1500))</script>";
const CHANGE_PASSWORD: &str = "<p>Logged in as u1</p><form><input type=password name=new></form>";

async fn serve() -> String {
    let app = Router::new()
        .route("/login", get(async || Html(LOGIN_FORM)))
        .route(
            "/signin",
            post(
                async |Form(form): Form<HashMap<String, String>>| -> Response {
                    let accepted = form.get("username").map(String::as_str) == Some(USERNAME)
                        && form.get("password").map(String::as_str) == Some(PASSWORD);
                    if !accepted {
                        return Html(LOGIN_FORM).into_response();
                    }

                    let mut headers = HeaderMap::new();
                    headers.insert(
                        header::SET_COOKIE,
                        HeaderValue::from_str(&format!("{COOKIE}; Path=/")).unwrap(),
                    );

                    (headers, Redirect::to("/change")).into_response()
                },
            ),
        )
        .route("/change", get(async || Html(CHANGE_PASSWORD)))
        .route("/late", get(async || Html(LATE_PAGE)))
        .route(
            "/account",
            get(async |headers: HeaderMap| -> Response {
                let signed_in = headers
                    .get(header::COOKIE)
                    .and_then(|cookie| cookie.to_str().ok())
                    .is_some_and(|cookie| cookie.contains(COOKIE));
                if signed_in {
                    Html("<p>Logged in as u1</p>").into_response()
                } else {
                    (StatusCode::SEE_OTHER, [(header::LOCATION, "/login")]).into_response()
                }
            }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await.unwrap() });

    origin
}

struct Fixture {
    _dir: tempfile::TempDir,
    app: Arc<App>,
    browsers: KillOnDrop,
    client: CallClient,
    origin: String,
}

async fn call(f: &Fixture, name: &str, input: Value) -> Result<Value, Error> {
    let mut context = ctx(&f.app);
    context.client = f.client.clone();

    ops::dispatch(context, ops::find(name).unwrap(), input).await
}

async fn fixture() -> Option<Fixture> {
    let (dir, app, build_id) = chrome_app(&[]).await?;
    add_profile(&app, build_id, PROFILE, false, IdleOverrides::default()).await;
    let client = ctx(&app).client;
    let browsers = KillOnDrop::new(&app, Vec::new());

    Some(Fixture {
        _dir: dir,
        app,
        browsers,
        client,
        origin: serve().await,
    })
}

async fn launch(f: &Fixture) -> (InstanceId, Tab) {
    let launched = call(
        f,
        "instance.launch",
        json!({"profile": PROFILE, "url": START_PAGE}),
    )
    .await
    .unwrap();
    let instance: Instance = serde_json::from_value(launched["instance"].clone()).unwrap();
    f.browsers.track(instance.id);

    (
        instance.id,
        serde_json::from_value(launched["tab"].clone()).unwrap(),
    )
}

async fn create_check(f: &Fixture, extra: Value) -> Value {
    let mut input = json!({
        "profile": PROFILE,
        "site": f.origin,
        "url": format!("{}/account", f.origin),
        "expect_text": EXPECT_TEXT,
    });
    input
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());

    call(f, "login_check.create", input).await.unwrap()
}

async fn credential(f: &Fixture) -> Value {
    call(
        f,
        "credential.create",
        json!({
            "site": f.origin,
            "login_url": format!("{}/login", f.origin),
            "username": USERNAME,
            "password": PASSWORD,
            "profile_ids": [PROFILE],
        }),
    )
    .await
    .unwrap()
}

async fn results(app: &Arc<App>) -> Vec<Value> {
    events_of(app, CHECK_RESULT).await
}

async fn events_of(app: &Arc<App>, kind: &str) -> Vec<Value> {
    let query = event::Query {
        since: None,
        kinds: vec![kind.to_owned()],
        subject: None,
        instance_id: None,
        from_ts: None,
        to_ts: None,
        order: brr_core::Order::Asc,
        page: Paging::new(Some(1000), None),
    };
    let (events, _) = app
        .store
        .run(move |c| event::list(c, &query))
        .await
        .unwrap();

    events.into_iter().map(|event| event.data).collect()
}

async fn open_tabs(f: &Fixture, instance_id: InstanceId) -> Vec<TabId> {
    f.app
        .instances
        .view(&instance_id)
        .unwrap()
        .tabs
        .iter()
        .filter(|tab| tab.state != brr_core::TabState::Closed)
        .map(|tab| tab.id)
        .collect()
}

#[tokio::test]
async fn runs_on_running() {
    let Some(f) = fixture().await else { return };
    create_check(&f, json!({})).await;

    launch(&f).await;

    let found = tokio::time::timeout(RESULT_TIMEOUT, async {
        loop {
            let found = results(&f.app).await;
            if !found.is_empty() {
                return found;
            }
            tokio::time::sleep(POLL).await;
        }
    })
    .await
    .unwrap();
    assert_eq!(found[0]["status"], "failed");
    let listed = call(&f, "profile.get", json!({"profile": PROFILE}))
        .await
        .unwrap();
    assert_eq!(listed["login_status"], "failed");
}

#[tokio::test]
async fn auto_relogin() {
    let Some(f) = fixture().await else { return };
    let credential = credential(&f).await;
    let check = create_check(
        &f,
        json!({"credential_id": credential["id"], "auto_relogin": true}),
    )
    .await;
    let (instance_id, _) = launch(&f).await;
    let tabs_before = open_tabs(&f, instance_id).await;

    let ran = call(
        &f,
        "login_check.run",
        json!({"login_check_id": check["id"]}),
    )
    .await
    .unwrap();

    assert_eq!(ran["last_status"], "ok");
    // The browser may close its own blank tab meanwhile; the check's Tab must be gone.
    assert!(
        open_tabs(&f, instance_id)
            .await
            .iter()
            .all(|tab| tabs_before.contains(tab))
    );
}

#[tokio::test]
async fn relogin_suspends_after_three_failures() {
    let Some(f) = fixture().await else { return };
    let wrong = call(
        &f,
        "credential.create",
        json!({
            "site": f.origin,
            "login_url": format!("{}/login", f.origin),
            "username": USERNAME,
            "password": "wrong",
            "profile_ids": [PROFILE],
        }),
    )
    .await
    .unwrap();
    let check = create_check(
        &f,
        json!({"credential_id": wrong["id"], "auto_relogin": true}),
    )
    .await;
    launch(&f).await;
    let run = async || {
        call(
            &f,
            "login_check.run",
            json!({"login_check_id": check["id"]}),
        )
        .await
        .unwrap()
    };

    for _ in 0..3 {
        assert_eq!(run().await["last_status"], "failed");
    }
    let suspended = events_of(&f.app, "login.relogin_suspended").await;
    assert_eq!(suspended.len(), 1, "{suspended:?}");
    assert_eq!(suspended[0]["failures"], 3);
    let attempts = events_of(&f.app, "login.performed").await.len();

    assert_eq!(run().await["last_status"], "failed");

    assert_eq!(events_of(&f.app, "login.performed").await.len(), attempts);
    assert_eq!(events_of(&f.app, "login.relogin_suspended").await.len(), 1);
}
