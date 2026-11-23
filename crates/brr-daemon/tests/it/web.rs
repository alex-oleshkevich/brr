#![allow(clippy::unwrap_used)]

use crate::common;

use std::{
    collections::HashSet,
    fs,
    path::{Path, PathBuf},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use axum::{
    Json, Router,
    extract::State,
    http::{
        HeaderMap, StatusCode, Uri,
        header::{CONTENT_DISPOSITION, CONTENT_TYPE, USER_AGENT},
    },
    response::{Html, IntoResponse, Response},
    routing::get,
};
use brr_camoufox::data::fpgen_pin;
use brr_core::{
    AdmissionMode, Artifact, ArtifactKind, Asset, AssetId, AssetKind, Build, BuildId, BuildSource,
    BuildState, Capability, EndReason, Engine, Error, Event, IdleOverrides, InstanceId,
    InstanceState, Order, Page, TabId, TabState, WaitUntil, now_ms,
    web::{AttemptOutcome, BlockReason, ContentMode, SearchEngine, SearchHit},
};
use brr_daemon::{
    App, Ctx, ops,
    services::{instances::LaunchRequest, web::serp},
};
use brr_store::{artifact, asset, build, event, instance};
use serde_json::{Value, json};
use tempfile::TempDir;
use tokio::time;

use common::{KillOnDrop, TEST_BUILD_VERSION, add_profile, boot, ctx, row};

const CAMOUFOX_ENV: &str = "BRR_TEST_CAMOUFOX";
const MODEL_ENV: &str = "BRR_TEST_FPGEN_MODEL";
const CAMOUFOX_VERSION: &str = "158.0.1-beta.41";
const ADBLOCK_ENV: &str = "BRR_CONTENT__ADBLOCK_LISTS";
const STATE_CHANGED: &str = "instance.state_changed";
const FETCH: &str = "web.fetch";
const FETCH_MANY: &str = "web.fetch_many";
const SNAPSHOT: &str = "tab.snapshot";
const ARTICLE_HEADING: &str = "Kept heading";
const ASIDE_TEXT: &str = "Aside inside the article";
const NAV_TEXT: &str = "Site navigation";
const FOOTER_TEXT: &str = "Site footer";
const PDF_TEXT: &str = "brrpdftext";
const ARTICLE: &str = r#"<html><head><title>Article</title></head><body>
<nav><a href="/">Site navigation</a></nav>
<article><header><h1>Kept heading</h1></header><p>The body of the article.</p><aside><p>Aside inside the article</p></aside></article>
<footer><p>Site footer</p></footer>
</body></html>"#;
const PDF_MIME: &str = "application/pdf";
const ZIP_MIME: &str = "application/zip";
const PDF_ATTACHMENT: &str = "attachment; filename=\"doc.pdf\"";
const ZIP_ATTACHMENT: &str = "attachment; filename=\"archive.zip\"";
const CORRUPT_PDF: &[u8] = b"%PDF-1.4\nthis is not a pdf at all\n";
const ZIP_BYTES: &[u8] = b"PK\x03\x04 not a page";
const BIG_PDF_BYTES: usize = 21 * 1024 * 1024;
const UNREACHABLE: &str = "http://127.0.0.1:1/";
const CHROME_UA_MARKER: &str = "Chrome";
const HANG_TIMEOUT_MS: u64 = 5000;
// Stopping the browser after the deadline is not part of the fetch's own time.
const STOP_ALLOWANCE: Duration = Duration::from_secs(15);
const MANY_CONCURRENCY: usize = 2;
const DOWNLOAD_HELP_WORD: &str = "download_max_mb";
const PAGE_KB_ENV: (&str, &str) = ("BRR_FETCH__PAGE_KB", "16");
const PAGE_BYTES: usize = 16 * 1024;
const LONG_PARAGRAPHS: usize = 800;
const ONE_INSTANCE_ENV: (&str, &str) = ("BRR_LIMITS__MAX_INSTANCES", "1");
const QUEUED_TIMEOUT_MS: u64 = 3000;
const FILLER_PROFILE: &str = "filler";
const FILLER_PRIORITY: u8 = 5;
// How long a cancelled launch is watched for a start after the capacity frees.
const NEVER_STARTS_WINDOW: Duration = Duration::from_secs(5);
const POLL: Duration = Duration::from_millis(100);
const WAIT: Duration = Duration::from_secs(30);
const CHALLENGE_WAIT_ENV: (&str, &str) = ("BRR_FETCH__CHALLENGE_WAIT_S", "3");
const CHALLENGE_WAIT: Duration = Duration::from_secs(3);
const NO_SOLVE_ENV: (&str, &str) = ("BRR_FETCH__SOLVE_CAPTCHA", "false");
const PROVIDER_ENV: &str = "BRR_CAPTCHA__PROVIDER_URL";
const CAPTCHA_SETTINGS: &str = "captcha.settings_set";
const API_KEY: &str = "2cap-KEY-1234";
const SOLVED_TOKEN: &str = "tok";
// A captcha widget on a normal page (a login form): no block, so nothing is solved. brr's
// detector reads the widget; the callback is where the real script would call back.
const CAPTCHA_PAGE: &str = r#"<html><head><title>Captcha</title></head><body><main><h1>Behind a captcha</h1>
<div class="g-recaptcha" data-sitekey="K2"></div>
<textarea name="g-recaptcha-response"></textarea></main>
<script>window.___grecaptcha_cfg = {clients: {0: {w: {callback: (t) => { document.title = 'solved:' + t; }}}}};</script>
</body></html>"#;
// The image request never answers, so `load` never fires.
const NEVER_LOADS_PAGE: &str = r#"<html><head><title>Slow</title></head><body><main><h1>Kept heading</h1>
<img src="/hang" alt=""></main></body></html>"#;
const ATTEMPT_TIMEOUT_ENV: (&str, &str) = ("BRR_FETCH__ATTEMPT_TIMEOUT_S", "30");
// Well under the attempt timeout: DOMContentLoaded plus the bounded network-idle settle.
const NO_LOAD_BOUND: Duration = Duration::from_secs(20);
const CHALLENGE_CLEARS_PAGE: &str = r#"<html><head><title>Checking</title></head><body><main><h1>Kept heading</h1></main>
<form id="challenge-form"></form>
<script>setTimeout(() => document.getElementById('challenge-form').remove(), 2000);</script>
</body></html>"#;
const CHALLENGE_STAYS_PAGE: &str = r#"<html><head><title>Checking</title></head><body><main><h1>Kept heading</h1></main>
<form id="challenge-form"></form>
</body></html>"#;
// A challenge that is a captcha: the marker goes once the solved token lands in the textarea.
const CAPTCHA_CHALLENGE_PAGE: &str = r#"<html><head><title>Checking</title></head><body><main><h1>Kept heading</h1>
<form id="challenge-form"><div class="g-recaptcha" data-sitekey="K2"></div>
<textarea name="g-recaptcha-response"></textarea></form></main>
<script>window.___grecaptcha_cfg = {clients: {0: {w: {callback: (t) => { document.title = 'solved:' + t; }}}}};
const poll = setInterval(() => {
  const answer = document.querySelector('textarea[name="g-recaptcha-response"]');
  if (answer && answer.value) { document.getElementById('challenge-form').remove(); clearInterval(poll); }
}, 100);</script>
</body></html>"#;
const FIXTURE_LIMIT: u32 = 10;
const SERP_NAVIGATE_TIMEOUT: Duration = Duration::from_secs(30);
const REAL_MIN_HITS: usize = 5;
const HTTPS: &str = "https://";
// The saved Brave page's Reddit result shows a title where a path would be.
const BRAVE_ORIGIN_ONLY: &str = "https://reddit.com";
// Brave's proof of work in miniature: the challenge goes a second after Verify is pressed.
const CHALLENGE_CLICK_PAGE: &str = r#"<html><head><title>Checking</title></head><body><main><h1>Kept heading</h1></main>
<form id="challenge-form"><button type="button" onclick="setTimeout(() => document.getElementById('challenge-form').remove(), 1000)">Verify</button></form>
</body></html>"#;
const SERP_PAGES: [(&str, &str); 10] = [
    ("serp/google", include_str!("../fixtures/serp/google.html")),
    (
        "serp/google-empty",
        include_str!("../fixtures/serp/google-empty.html"),
    ),
    (
        "serp/duckduckgo",
        include_str!("../fixtures/serp/duckduckgo.html"),
    ),
    (
        "serp/duckduckgo-empty",
        include_str!("../fixtures/serp/duckduckgo-empty.html"),
    ),
    (
        "serp/duckduckgo-challenge",
        include_str!("../fixtures/serp/duckduckgo-challenge.html"),
    ),
    ("serp/brave", include_str!("../fixtures/serp/brave.html")),
    (
        "serp/brave-empty",
        include_str!("../fixtures/serp/brave-empty.html"),
    ),
    (
        "serp/brave-challenge",
        include_str!("../fixtures/serp/brave-challenge.html"),
    ),
    (
        "serp/google-real",
        include_str!("../fixtures/serp/google-real.html"),
    ),
    (
        "serp/brave-real",
        include_str!("../fixtures/serp/brave-real.html"),
    ),
];
// The organic results every engine's fixture holds; the same values as serp's unit tests.
const ORGANIC: &[(&str, &str, &str)] = &[
    (
        "tokio::select - Rust",
        "https://docs.rs/tokio/latest/tokio/macro.select.html",
        "Waits on multiple concurrent branches.",
    ),
    (
        "Tokio tutorial",
        "https://tokio.rs/tokio/tutorial",
        "The async runtime for Rust.",
    ),
    (
        "Crate tokio",
        "https://docs.rs/tokio/latest/tokio/index.html",
        "A runtime for writing reliable async applications.",
    ),
];

struct Setup {
    dir: TempDir,
    app: Arc<App>,
    base: String,
    build_id: BuildId,
}

// A 2captcha stand-in: counts tasks, and fails every result while `reject` is set.
#[derive(Default)]
struct Provider {
    tasks: Mutex<Vec<Value>>,
    reject: AtomicBool,
}

async fn provider(
    State(fake): State<Arc<Provider>>,
    uri: Uri,
    Json(body): Json<Value>,
) -> Json<Value> {
    Json(match uri.path() {
        "/createTask" => {
            fake.tasks.lock().unwrap().push(body["task"].clone());
            json!({"errorId": 0, "taskId": 7})
        }
        "/getTaskResult" if fake.reject.load(Ordering::SeqCst) => {
            json!({"errorId": 1, "errorCode": "ERROR_CAPTCHA_UNSOLVABLE"})
        }
        "/getTaskResult" => json!({
            "errorId": 0,
            "status": "ready",
            "cost": "0.00299",
            "solution": {"gRecaptchaResponse": SOLVED_TOKEN},
        }),
        "/getBalance" => json!({"errorId": 0, "balance": 1.5}),
        _ => json!({"errorId": 1, "errorCode": "ERROR_UNEXPECTED"}),
    })
}

fn tiny_pdf(text: &str) -> Vec<u8> {
    let content = format!("BT /F1 24 Tf 72 720 Td ({text}) Tj ET");
    let objects = [
        "<< /Type /Catalog /Pages 2 0 R >>".to_owned(),
        "<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_owned(),
        "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_owned(),
        format!("<< /Length {} >>\nstream\n{content}\nendstream", content.len()),
        "<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>"
            .to_owned(),
    ];

    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (index, object) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend(format!("{} 0 obj\n{object}\nendobj\n", index + 1).bytes());
    }
    let xref = pdf.len();
    pdf.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    for offset in offsets {
        pdf.extend(format!("{offset:010} 00000 n \n").bytes());
    }
    pdf.extend(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .bytes(),
    );

    pdf
}

fn file(mime: &'static str, disposition: Option<&'static str>, body: Vec<u8>) -> Response {
    match disposition {
        Some(disposition) => (
            [(CONTENT_TYPE, mime), (CONTENT_DISPOSITION, disposition)],
            body,
        )
            .into_response(),
        None => ([(CONTENT_TYPE, mime)], body).into_response(),
    }
}

fn long_page() -> String {
    let paragraphs: String = (0..LONG_PARAGRAPHS)
        .map(|n| {
            format!("<p>Paragraph {n} of the long page, with enough words to fill a line.</p>")
        })
        .collect();

    format!("<html><head><title>Long</title></head><body><main>{paragraphs}</main></body></html>")
}

fn fixture() -> Router {
    let mut big = tiny_pdf(PDF_TEXT);
    big.resize(BIG_PDF_BYTES, b' ');
    let long = long_page();

    let mut router = Router::new()
        .route("/list.txt", get(|| async { "! no rules\n" }))
        .route("/article", get(|| async { Html(ARTICLE) }))
        .route(
            "/forbidden",
            get(|| async { (StatusCode::FORBIDDEN, Html(ARTICLE)) }),
        )
        .route(
            "/chromium-forbidden",
            get(|headers: HeaderMap| async move {
                let chromium = headers
                    .get(USER_AGENT)
                    .and_then(|agent| agent.to_str().ok())
                    .is_some_and(|agent| agent.contains(CHROME_UA_MARKER));
                let status = if chromium {
                    StatusCode::FORBIDDEN
                } else {
                    StatusCode::OK
                };

                (status, Html(ARTICLE))
            }),
        )
        .route(
            "/hang",
            get(|| async { std::future::pending::<&'static str>().await }),
        )
        .route(
            "/attachment.pdf",
            get(|| async { file(PDF_MIME, Some(PDF_ATTACHMENT), tiny_pdf(PDF_TEXT)) }),
        )
        .route(
            "/inline.pdf",
            get(|| async { file(PDF_MIME, None, tiny_pdf(PDF_TEXT)) }),
        )
        .route(
            "/corrupt.pdf",
            get(|| async { file(PDF_MIME, Some(PDF_ATTACHMENT), CORRUPT_PDF.to_vec()) }),
        )
        .route(
            "/archive.zip",
            get(|| async { file(ZIP_MIME, Some(ZIP_ATTACHMENT), ZIP_BYTES.to_vec()) }),
        )
        .route(
            "/big.pdf",
            get(move || {
                let body = big.clone();
                async move { file(PDF_MIME, Some(PDF_ATTACHMENT), body) }
            }),
        )
        .route(
            "/long",
            get(move || {
                let body = long.clone();
                async move { Html(body) }
            }),
        )
        .route("/captcha-widget", get(|| async { Html(CAPTCHA_PAGE) }))
        .route("/never-loads", get(|| async { Html(NEVER_LOADS_PAGE) }))
        .route(
            "/captcha-challenge",
            get(|| async { Html(CAPTCHA_CHALLENGE_PAGE) }),
        )
        .route(
            "/challenge-clears",
            get(|| async { Html(CHALLENGE_CLEARS_PAGE) }),
        )
        .route(
            "/challenge-stays",
            get(|| async { Html(CHALLENGE_STAYS_PAGE) }),
        )
        .route(
            "/challenge-click",
            get(|| async { Html(CHALLENGE_CLICK_PAGE) }),
        );
    for (path, html) in SERP_PAGES {
        router = router.route(&format!("/{path}"), get(move || async move { Html(html) }));
    }

    router
}

async fn serve(router: Router) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(std::future::IntoFuture::into_future(axum::serve(
        listener, router,
    )));

    format!("http://{addr}/")
}

async fn insert_build(app: &Arc<App>, row: Build) {
    app.store
        .run(move |c| build::insert(c, &row))
        .await
        .unwrap();
}

fn build_row(source: BuildSource, engine: Engine, version: &str, path: &Path) -> Build {
    Build {
        id: BuildId::new(),
        source,
        engine,
        name: source.as_str().to_owned(),
        version: version.to_owned(),
        channel: None,
        path: path.to_path_buf(),
        state: BuildState::Registered,
        sha256: None,
        size_bytes: 0,
        capabilities: vec![Capability::Screencast],
        installed_at: None,
        last_referenced_at: None,
    }
}

// BRR_TEST_CHROME registered as the fingerprint-chromium Build: it ignores the fingerprint switch.
async fn setup(env: &[(&str, &str)]) -> Option<Setup> {
    let chrome = common::chrome()?;
    let base = serve(fixture()).await;
    let lists = format!("[\"{base}list.txt\"]");
    let mut all = vec![(ADBLOCK_ENV, lists.as_str())];
    all.extend_from_slice(env);
    let dir = TempDir::new().unwrap();
    let app = App::start(boot(dir.path(), &all)).await.unwrap();
    let fingerprint = build_row(
        BuildSource::FingerprintChromium,
        Engine::Chromium,
        TEST_BUILD_VERSION,
        &chrome,
    );
    let build_id = fingerprint.id;
    insert_build(&app, fingerprint).await;

    Some(Setup {
        dir,
        app,
        base,
        build_id,
    })
}

async fn add_camoufox(setup: &Setup) -> bool {
    let Some(binary) = std::env::var_os(CAMOUFOX_ENV).map(PathBuf::from) else {
        eprintln!("skipped: {CAMOUFOX_ENV} is not set");
        return false;
    };
    let Some(model) = std::env::var_os(MODEL_ENV).map(PathBuf::from) else {
        eprintln!("skipped: {MODEL_ENV} is not set");
        return false;
    };
    // The GeoIP row only has to exist: nothing here opens the database.
    let database = setup.dir.path().join("geoip.mmdb");
    fs::write(&database, b"").unwrap();
    let fonts = binary.parent().unwrap().join("fonts");
    let row = |kind, version: &str, path| Asset {
        id: AssetId::new(),
        kind,
        version: version.to_owned(),
        path,
        updated_at: now_ms(),
    };
    let rows = [
        row(AssetKind::FontsBundle, "v1", fonts),
        row(AssetKind::FpgenModel, &fpgen_pin().sha256, model),
        row(AssetKind::GeoipDb, "test", database),
    ];
    setup
        .app
        .store
        .run(move |c| rows.iter().try_for_each(|row| asset::put(c, row)))
        .await
        .unwrap();
    insert_build(
        &setup.app,
        build_row(
            BuildSource::Camoufox,
            Engine::Camoufox,
            CAMOUFOX_VERSION,
            &binary,
        ),
    )
    .await;

    true
}

async fn call(context: &Ctx, name: &str, input: Value) -> Result<Value, Error> {
    ops::dispatch(context.clone(), ops::find(name).unwrap(), input).await
}

fn running(app: &Arc<App>) -> Vec<InstanceId> {
    app.instances
        .views()
        .into_iter()
        .filter(|view| !view.instance.state.is_final())
        .map(|view| view.instance.id)
        .collect()
}

async fn downloads(app: &Arc<App>) -> Vec<Artifact> {
    let filter = artifact::Filter {
        kind: Some(ArtifactKind::Download),
        profile_id: None,
        instance_id: None,
    };
    let (found, _) = app
        .store
        .run(move |c| artifact::list(c, &filter, &Page::new(Some(100), None)))
        .await
        .unwrap();

    found
}

async fn state_events(app: &Arc<App>) -> Vec<Event> {
    let query = event::Query {
        since: None,
        kinds: vec![STATE_CHANGED.to_owned()],
        subject: None,
        instance_id: None,
        from_ts: None,
        to_ts: None,
        order: Order::Asc,
        page: Page::new(Some(1000), None),
    };
    let (events, _) = app
        .store
        .run(move |c| event::list(c, &query))
        .await
        .unwrap();

    events
}

fn instance_of(event: &Event) -> InstanceId {
    serde_json::from_value(event.data["instance_id"].clone()).unwrap()
}

fn ended(event: &Event) -> bool {
    serde_json::from_value::<InstanceState>(event.data["to"].clone())
        .is_ok_and(InstanceState::is_final)
}

fn outcome(error: Error) -> (bool, Vec<AttemptOutcome>) {
    match error {
        Error::WebFetchFailed {
            timed_out,
            attempts,
        } => (
            timed_out,
            attempts.into_iter().map(|attempt| attempt.result).collect(),
        ),
        other => panic!("unexpected error {other:?}"),
    }
}

fn field_of(error: Error) -> String {
    match error {
        Error::InvalidArgument { field, .. } => field,
        other => panic!("unexpected error {other:?}"),
    }
}

fn skipped() -> AttemptOutcome {
    AttemptOutcome::Skipped {
        reason: "not_installed".to_owned(),
    }
}

#[tokio::test]
async fn main_content_without_page_chrome() {
    let Some(setup) = setup(&[]).await else {
        return;
    };
    let app = &setup.app;
    let browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);

    let fetched = call(
        &context,
        FETCH,
        json!({"url": format!("{}article", setup.base), "keep": true}),
    )
    .await
    .unwrap();

    let instance_id: InstanceId = serde_json::from_value(fetched["instance_id"].clone()).unwrap();
    let tab_id: TabId = serde_json::from_value(fetched["tab_id"].clone()).unwrap();
    browsers.track(instance_id);
    assert_eq!(fetched["status"], 200);
    assert_eq!(fetched["engine"], "fingerprint_chromium");
    assert_eq!(fetched["content_type"], "page");
    let text = fetched["text"].as_str().unwrap();
    assert!(text.contains(ARTICLE_HEADING), "{text}");
    assert!(text.contains(ASIDE_TEXT), "{text}");
    assert!(!text.contains(NAV_TEXT), "{text}");
    assert!(!text.contains(FOOTER_TEXT), "{text}");

    let page = app.instances.page(&instance_id, &tab_id).await.unwrap();
    let before = page.html().await.unwrap();
    page.snapshot_main(ContentMode::Main).await.unwrap();
    assert_eq!(page.html().await.unwrap(), before);

    app.instances
        .stop(app, &instance_id, EndReason::Stop)
        .await
        .unwrap();
}

#[tokio::test]
async fn kept_tab_stays_usable() {
    let Some(setup) = setup(&[]).await else {
        return;
    };
    let app = &setup.app;
    let browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);

    let fetched = call(
        &context,
        FETCH,
        json!({"url": format!("{}article", setup.base), "keep": true}),
    )
    .await
    .unwrap();

    let instance_id: InstanceId = serde_json::from_value(fetched["instance_id"].clone()).unwrap();
    browsers.track(instance_id);
    let view = app.instances.view(&instance_id).unwrap();
    let open: Vec<_> = view
        .tabs
        .iter()
        .filter(|tab| tab.state != TabState::Closed)
        .collect();
    assert_eq!(open.len(), 1);
    assert_eq!(fetched["tab_id"], json!(open[0].id));
    let snapshot = call(&context, SNAPSHOT, json!({"tab_id": open[0].id}))
        .await
        .unwrap();
    assert!(snapshot["snapshot"].to_string().contains(NAV_TEXT));

    let refused = call(
        &context,
        FETCH,
        json!({"url": format!("{}article", setup.base), "cursor": "0:0", "keep": true}),
    )
    .await
    .unwrap_err();
    assert_eq!(field_of(refused), "keep");

    app.instances
        .stop(app, &instance_id, EndReason::Stop)
        .await
        .unwrap();
}

#[tokio::test]
async fn blocked_everywhere_and_out_of_time() {
    let Some(setup) = setup(&[]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);

    let blocked = call(
        &context,
        FETCH,
        json!({"url": format!("{}forbidden", setup.base)}),
    )
    .await
    .unwrap_err();
    assert_eq!(
        outcome(blocked),
        (
            false,
            vec![
                AttemptOutcome::Blocked {
                    reason: BlockReason::Http403
                },
                skipped(),
                skipped(),
            ]
        )
    );
    assert!(running(app).is_empty());

    let started = Instant::now();
    let hung = call(
        &context,
        FETCH,
        json!({"url": format!("{}hang", setup.base), "timeout": HANG_TIMEOUT_MS}),
    )
    .await
    .unwrap_err();
    assert!(started.elapsed() < Duration::from_millis(HANG_TIMEOUT_MS) + STOP_ALLOWANCE);
    let (timed_out, attempts) = outcome(hung);
    assert!(timed_out);
    assert!(matches!(attempts[0], AttemptOutcome::Failed { .. }));
    assert!(running(app).is_empty());
}

#[tokio::test]
async fn escalates_to_camoufox() {
    let Some(setup) = setup(&[]).await else {
        return;
    };
    if !add_camoufox(&setup).await {
        return;
    }
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);

    let fetched = call(
        &context,
        FETCH,
        json!({"url": format!("{}chromium-forbidden", setup.base)}),
    )
    .await
    .unwrap();

    assert_eq!(fetched["engine"], "camoufox");
    let attempts = fetched["attempts"].as_array().unwrap();
    assert_eq!(attempts.len(), 2);
    assert_eq!(attempts[0]["engine"], "fingerprint_chromium");
    assert_eq!(
        attempts[0]["result"],
        json!({"outcome": "blocked", "reason": "http_403"})
    );
    assert_eq!(attempts[1]["engine"], "camoufox");
    assert_eq!(attempts[1]["result"], json!({"outcome": "ok"}));

    let events = state_events(app).await;
    let mut order: Vec<InstanceId> = Vec::new();
    for event in &events {
        let instance_id = instance_of(event);
        if !order.contains(&instance_id) {
            order.push(instance_id);
        }
    }
    assert_eq!(order.len(), 2);
    let first_ended = events
        .iter()
        .filter(|event| instance_of(event) == order[0] && ended(event))
        .map(|event| event.seq)
        .min()
        .unwrap();
    let second_began = events
        .iter()
        .filter(|event| instance_of(event) == order[1])
        .map(|event| event.seq)
        .min()
        .unwrap();
    assert!(first_ended < second_began);
}

#[tokio::test]
async fn fetch_many_in_order_and_bounded() {
    let Some(setup) = setup(&[]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    let article = format!("{}article", setup.base);

    let fetched = call(
        &context,
        FETCH_MANY,
        json!({"urls": [article, UNREACHABLE, article], "concurrency": MANY_CONCURRENCY}),
    )
    .await
    .unwrap();

    let results = fetched["results"].as_array().unwrap();
    assert_eq!(results.len(), 3);
    assert_eq!(results[0]["status"], "ok");
    assert_eq!(results[1]["status"], "error");
    assert_eq!(results[1]["url"], UNREACHABLE);
    assert_eq!(results[2]["status"], "ok");

    let mut live = HashSet::new();
    let mut most = 0;
    for event in state_events(app).await {
        if ended(&event) {
            live.remove(&instance_of(&event));
        } else {
            live.insert(instance_of(&event));
        }
        most = most.max(live.len());
    }
    assert!(most <= MANY_CONCURRENCY, "{most} instances at once");

    let refused = call(
        &context,
        FETCH_MANY,
        json!({"urls": [article], "keep": true}),
    )
    .await
    .unwrap_err();
    assert_eq!(field_of(refused), "keep");
}

#[tokio::test]
async fn pdf_text_and_download_errors() {
    let Some(setup) = setup(&[]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    let url = |path: &str| json!({"url": format!("{}{path}", setup.base)});

    for path in ["attachment.pdf", "inline.pdf"] {
        let fetched = call(&context, FETCH, url(path)).await.unwrap();

        assert_eq!(fetched["content_type"], "pdf", "{path}");
        assert!(
            fetched["text"].as_str().unwrap().contains(PDF_TEXT),
            "{path}: {fetched}"
        );
    }

    let zip = call(&context, FETCH, url("archive.zip")).await.unwrap_err();
    assert_eq!(field_of(zip), "url");

    let big = call(&context, FETCH, url("big.pdf")).await.unwrap_err();
    assert!(big.to_string().contains(DOWNLOAD_HELP_WORD), "{big}");
    assert_eq!(field_of(big), "url");

    let corrupt = call(&context, FETCH, url("corrupt.pdf")).await.unwrap_err();
    let (_, attempts) = outcome(corrupt);
    assert!(
        matches!(&attempts[0], AttemptOutcome::Failed { code, .. } if code == "pdf_unreadable"),
        "{attempts:?}"
    );

    let alive = call(&context, FETCH, url("article")).await.unwrap();
    assert_eq!(alive["status"], 200);
    assert!(downloads(app).await.is_empty());
    assert!(running(app).is_empty());
}

async fn instance_ids(app: &Arc<App>) -> Vec<InstanceId> {
    app.store.run(|c| instance::all_ids(c)).await.unwrap()
}

async fn new_instance(app: &Arc<App>, known: &[InstanceId]) -> InstanceId {
    time::timeout(WAIT, async {
        loop {
            let ids = instance_ids(app).await;
            if let Some(found) = ids.into_iter().find(|id| !known.contains(id)) {
                return found;
            }
            time::sleep(POLL).await;
        }
    })
    .await
    .unwrap()
}

async fn wait_cancelled(app: &Arc<App>, instance_id: InstanceId) {
    time::timeout(WAIT, async {
        loop {
            let found = row(app, instance_id).await;
            if found.state.is_final() {
                assert_eq!(found.end_reason, Some(EndReason::Cancel));
                return;
            }
            time::sleep(POLL).await;
        }
    })
    .await
    .unwrap();
}

async fn captcha_setup(env: &[(&str, &str)]) -> Option<(Setup, Arc<Provider>)> {
    let fake = Arc::new(Provider::default());
    let served = serve(
        Router::new()
            .fallback(provider)
            .with_state(Arc::clone(&fake)),
    )
    .await;
    let origin = served.trim_end_matches('/').to_owned();
    let mut all = vec![(PROVIDER_ENV, origin.as_str())];
    all.extend_from_slice(env);
    let setup = setup(&all).await?;

    Some((setup, fake))
}

fn captcha_blocked() -> (bool, Vec<AttemptOutcome>) {
    (
        false,
        vec![
            AttemptOutcome::Blocked {
                reason: BlockReason::Captcha,
            },
            skipped(),
            skipped(),
        ],
    )
}

#[tokio::test]
async fn queued_attempt_is_cancelled() {
    let Some(setup) = setup(&[ONE_INSTANCE_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    let article = format!("{}article", setup.base);
    let filler = add_profile(
        app,
        setup.build_id,
        FILLER_PROFILE,
        false,
        IdleOverrides::default(),
    )
    .await;
    let (running_one, _) = app
        .instances
        .launch(
            app,
            LaunchRequest {
                profile: filler,
                display: None,
                priority: FILLER_PRIORITY,
                admission: AdmissionMode::Queue,
                force: false,
                on_created: None,
            },
        )
        .await
        .unwrap();
    browsers.track(running_one.id);

    let expired = call(
        &context,
        FETCH,
        json!({"url": article, "timeout": QUEUED_TIMEOUT_MS}),
    )
    .await
    .unwrap_err();
    let (timed_out, _) = outcome(expired);
    assert!(timed_out);
    let first = new_instance(app, &[running_one.id]).await;
    wait_cancelled(app, first).await;

    // A caller that goes away while its launch waits for room.
    let dropped = context.clone();
    let url = article.clone();
    let fetching = tokio::spawn(async move { call(&dropped, FETCH, json!({"url": url})).await });
    let second = new_instance(app, &[running_one.id, first]).await;
    fetching.abort();
    wait_cancelled(app, second).await;

    app.instances
        .stop(app, &running_one.id, EndReason::Stop)
        .await
        .unwrap();
    let watched_until = Instant::now() + NEVER_STARTS_WINDOW;
    while Instant::now() < watched_until {
        for instance_id in [first, second] {
            let found = row(app, instance_id).await;
            assert!(found.state.is_final(), "{instance_id} came back");
            assert_eq!(found.started_at, None, "{instance_id} started");
        }
        time::sleep(POLL).await;
    }
}

#[tokio::test]
async fn long_result_pages_by_cursor() {
    let Some(setup) = setup(&[PAGE_KB_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    let long = format!("{}long", setup.base);

    let first = call(&context, FETCH, json!({"url": long, "keep": true}))
        .await
        .unwrap();

    let instance_id: InstanceId = serde_json::from_value(first["instance_id"].clone()).unwrap();
    let tab_id: TabId = serde_json::from_value(first["tab_id"].clone()).unwrap();
    browsers.track(instance_id);
    let page = app.instances.page(&instance_id, &tab_id).await.unwrap();
    let full = page.snapshot_main(ContentMode::Main).await.unwrap();
    let launched = instance_ids(app).await.len();
    assert_eq!(first["total_bytes"], json!(full.len()));

    let mut pages = vec![first["text"].as_str().unwrap().to_owned()];
    let mut cursor = first["next_cursor"].as_str().map(str::to_owned);
    assert!(cursor.is_some());
    while let Some(next) = cursor {
        let following = call(&context, FETCH, json!({"url": long, "cursor": next}))
            .await
            .unwrap();
        assert_eq!(following["attempts"], json!([]));
        cursor = following["next_cursor"].as_str().map(str::to_owned);
        pages.push(following["text"].as_str().unwrap().to_owned());
    }

    assert!(pages.len() > 1);
    assert!(pages.iter().all(|text| text.len() <= PAGE_BYTES));
    assert!(
        pages[..pages.len() - 1]
            .iter()
            .all(|text| text.ends_with('\n'))
    );
    assert_eq!(pages.concat(), full);
    assert_eq!(instance_ids(app).await.len(), launched);

    app.instances
        .stop(app, &instance_id, EndReason::Stop)
        .await
        .unwrap();
}

#[tokio::test]
async fn serp_fixtures_in_a_browser() {
    let Some(setup) = setup(&[]).await else {
        return;
    };
    let app = &setup.app;
    let browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    let kept = call(
        &context,
        FETCH,
        json!({"url": format!("{}article", setup.base), "keep": true}),
    )
    .await
    .unwrap();
    let instance_id: InstanceId = serde_json::from_value(kept["instance_id"].clone()).unwrap();
    let tab_id: TabId = serde_json::from_value(kept["tab_id"].clone()).unwrap();
    browsers.track(instance_id);
    let page = app.instances.page(&instance_id, &tab_id).await.unwrap();
    let organic: Vec<SearchHit> = ORGANIC
        .iter()
        .map(|(title, url, snippet)| SearchHit {
            title: (*title).to_owned(),
            url: (*url).to_owned(),
            snippet: (*snippet).to_owned(),
        })
        .collect();
    let cases = [
        ("serp/google", SearchEngine::Google, true),
        ("serp/google-empty", SearchEngine::Google, false),
        ("serp/duckduckgo", SearchEngine::Duckduckgo, true),
        ("serp/duckduckgo-empty", SearchEngine::Duckduckgo, false),
        ("serp/brave", SearchEngine::Brave, true),
        ("serp/brave-empty", SearchEngine::Brave, false),
        ("serp/duckduckgo-challenge", SearchEngine::Duckduckgo, false),
        ("serp/brave-challenge", SearchEngine::Brave, false),
    ];

    for (path, engine, has_results) in cases {
        app.instances
            .navigate(
                &instance_id,
                &tab_id,
                format!("{}{path}", setup.base),
                WaitUntil::Domcontentloaded,
                SERP_NAVIGATE_TIMEOUT,
            )
            .await
            .unwrap();
        let challenged = page
            .evaluate_utility(serp::challenge_script())
            .await
            .unwrap()
            == json!(true);

        if path.ends_with("-challenge") {
            assert!(challenged, "{path}");
            continue;
        }
        let extracted = page
            .evaluate_utility(&serp::extract_script(engine, FIXTURE_LIMIT))
            .await
            .unwrap();
        let (hits, no_results) = serp::parse_extracted(extracted).unwrap();
        if has_results {
            assert_eq!(hits, organic, "{path}");
            assert!(!no_results, "{path}");
            assert!(!challenged, "{path}");
        } else {
            assert!(hits.is_empty(), "{path}");
            assert!(no_results, "{path}");
        }
    }

    // A saved live page: opaque /goto? links made absolute, resolved later by the search.
    app.instances
        .navigate(
            &instance_id,
            &tab_id,
            format!("{}serp/google-real", setup.base),
            WaitUntil::Domcontentloaded,
            SERP_NAVIGATE_TIMEOUT,
        )
        .await
        .unwrap();
    let extracted = page
        .evaluate_utility(&serp::extract_script(SearchEngine::Google, FIXTURE_LIMIT))
        .await
        .unwrap();
    let (hits, _) = serp::parse_extracted(extracted).unwrap();
    assert!(hits.len() >= REAL_MIN_HITS, "{hits:?}");
    for hit in &hits {
        assert!(!hit.title.is_empty(), "{hit:?}");
        assert!(hit.url.starts_with(serp::GOOGLE_GOTO), "{hit:?}");
    }

    // A saved live Brave page: cloaked /go/v1# links, targets rebuilt from the cite breadcrumbs.
    app.instances
        .navigate(
            &instance_id,
            &tab_id,
            format!("{}serp/brave-real", setup.base),
            WaitUntil::Domcontentloaded,
            SERP_NAVIGATE_TIMEOUT,
        )
        .await
        .unwrap();
    let extracted = page
        .evaluate_utility(&serp::extract_script(SearchEngine::Brave, FIXTURE_LIMIT))
        .await
        .unwrap();
    let (hits, _) = serp::parse_extracted(extracted).unwrap();
    assert!(hits.len() >= REAL_MIN_HITS, "{hits:?}");
    assert_eq!(hits[0].url, ORGANIC[0].1);
    for hit in &hits {
        assert!(!hit.title.is_empty(), "{hit:?}");
        assert!(hit.url.starts_with(HTTPS), "{hit:?}");
    }
    // Its breadcrumb is a title, not a path: only the origin is known.
    assert!(
        hits.iter().any(|hit| hit.url == BRAVE_ORIGIN_ONLY),
        "{hits:?}"
    );

    app.instances
        .stop(app, &instance_id, EndReason::Stop)
        .await
        .unwrap();
}

#[tokio::test]
async fn challenge_waits_then_blocks() {
    let Some(setup) = setup(&[CHALLENGE_WAIT_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);

    let cleared = call(
        &context,
        FETCH,
        json!({"url": format!("{}challenge-clears", setup.base)}),
    )
    .await
    .unwrap();
    assert_eq!(cleared["status"], 200);
    assert!(cleared["text"].as_str().unwrap().contains(ARTICLE_HEADING));

    let started = Instant::now();
    let stays = call(
        &context,
        FETCH,
        json!({"url": format!("{}challenge-stays", setup.base)}),
    )
    .await
    .unwrap_err();
    // Waited once before the captcha step and once after it.
    assert!(started.elapsed() >= CHALLENGE_WAIT * 2);
    assert_eq!(
        outcome(stays),
        (
            false,
            vec![
                AttemptOutcome::Blocked {
                    reason: BlockReason::Challenge
                },
                skipped(),
                skipped(),
            ]
        )
    );
    assert!(running(app).is_empty());
}

#[tokio::test]
async fn challenge_button_is_clicked() {
    let Some(setup) = setup(&[CHALLENGE_WAIT_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);

    let passed = call(
        &context,
        FETCH,
        json!({"url": format!("{}challenge-click", setup.base)}),
    )
    .await
    .unwrap();

    assert_eq!(passed["status"], 200);
    assert_eq!(passed["attempts"][0]["result"], json!({"outcome": "ok"}));
    assert!(passed["text"].as_str().unwrap().contains(ARTICLE_HEADING));
    assert!(running(app).is_empty());
}

#[tokio::test]
async fn captcha_solved_or_blocked_by_provider() {
    let Some((setup, fake)) = captcha_setup(&[CHALLENGE_WAIT_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    let page = json!({"url": format!("{}captcha-challenge", setup.base)});
    call(&context, CAPTCHA_SETTINGS, json!({"api_key": API_KEY}))
        .await
        .unwrap();

    let solved = call(&context, FETCH, page.clone()).await.unwrap();
    assert_eq!(solved["status"], 200);
    assert_eq!(solved["captcha"]["solved_by"], "provider");
    assert!(solved["captcha"]["captcha_type"].is_string(), "{solved}");
    assert_eq!(fake.tasks.lock().unwrap().len(), 1);

    fake.reject.store(true, Ordering::SeqCst);
    let failed = call(&context, FETCH, page).await.unwrap_err();
    assert_eq!(outcome(failed), captcha_blocked());
    assert!(running(app).is_empty());
}

#[tokio::test]
async fn captcha_challenge_is_solved() {
    let Some((setup, fake)) = captcha_setup(&[CHALLENGE_WAIT_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    call(&context, CAPTCHA_SETTINGS, json!({"api_key": API_KEY}))
        .await
        .unwrap();

    let solved = call(
        &context,
        FETCH,
        json!({"url": format!("{}captcha-challenge", setup.base)}),
    )
    .await
    .unwrap();

    assert_eq!(solved["status"], 200);
    assert_eq!(solved["engine"], "fingerprint_chromium");
    assert_eq!(solved["captcha"]["solved_by"], "provider");
    assert_eq!(solved["attempts"][0]["result"], json!({"outcome": "ok"}));
    assert!(solved["text"].as_str().unwrap().contains(ARTICLE_HEADING));
    assert_eq!(fake.tasks.lock().unwrap().len(), 1);
    assert!(running(app).is_empty());
}

#[tokio::test]
async fn captcha_without_key_is_blocked() {
    let Some((setup, fake)) = captcha_setup(&[CHALLENGE_WAIT_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);

    let blocked = call(
        &context,
        FETCH,
        json!({"url": format!("{}captcha-challenge", setup.base)}),
    )
    .await
    .unwrap_err();

    assert_eq!(outcome(blocked), captcha_blocked());
    assert!(fake.tasks.lock().unwrap().is_empty());
}

#[tokio::test]
async fn captcha_not_solved_when_turned_off() {
    let Some((setup, fake)) = captcha_setup(&[NO_SOLVE_ENV, CHALLENGE_WAIT_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    call(&context, CAPTCHA_SETTINGS, json!({"api_key": API_KEY}))
        .await
        .unwrap();

    let blocked = call(
        &context,
        FETCH,
        json!({"url": format!("{}captcha-challenge", setup.base)}),
    )
    .await
    .unwrap_err();

    assert_eq!(outcome(blocked), captcha_blocked());
    assert!(fake.tasks.lock().unwrap().is_empty());
}

#[tokio::test]
async fn harmless_captcha_widget_is_not_solved() {
    let Some((setup, fake)) = captcha_setup(&[CHALLENGE_WAIT_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    call(&context, CAPTCHA_SETTINGS, json!({"api_key": API_KEY}))
        .await
        .unwrap();

    let fetched = call(
        &context,
        FETCH,
        json!({"url": format!("{}captcha-widget", setup.base)}),
    )
    .await
    .unwrap();

    assert_eq!(fetched["status"], 200);
    assert_eq!(fetched["attempts"][0]["result"], json!({"outcome": "ok"}));
    assert!(fetched.get("captcha").is_none(), "{fetched}");
    assert!(fake.tasks.lock().unwrap().is_empty());
}

#[tokio::test]
async fn page_without_load_event_is_read() {
    let Some(setup) = setup(&[ATTEMPT_TIMEOUT_ENV]).await else {
        return;
    };
    let app = &setup.app;
    let _browsers = KillOnDrop::new(app, Vec::new());
    let context = ctx(app);
    let url = format!("{}never-loads", setup.base);
    let mut engines = vec!["fingerprint_chromium"];
    if add_camoufox(&setup).await {
        engines.push("camoufox");
    }

    for engine in engines {
        let started = Instant::now();
        let fetched = call(&context, FETCH, json!({"url": url, "engines": [engine]}))
            .await
            .unwrap();

        assert!(
            started.elapsed() < NO_LOAD_BOUND,
            "{engine}: {:?}",
            started.elapsed()
        );
        assert_eq!(fetched["engine"], engine);
        assert!(
            fetched["text"].as_str().unwrap().contains(ARTICLE_HEADING),
            "{fetched}"
        );
    }
    assert!(running(app).is_empty());
}
