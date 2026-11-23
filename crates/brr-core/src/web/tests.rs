use serde_json::json;
use test_case::test_case;

use super::{
    Attempt, AttemptOutcome, BlockReason, ContentType, FETCH_MANY_OP, FETCH_OP, FetchManyItem,
    FetchManyResult, FetchResult, SEARCH_OP, STATUS_ERROR, STATUS_OK, SearchEngine, SearchHit,
    SearchResult, render_fetch, render_fetch_many, render_search, text_render,
};
use crate::{BuildSource, Error};

const BUILD_ID: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
const INSTANCE_ID: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAW";
const TAB_ID: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAX";
const VERSION: &str = "142.0.7444.175";
const PAGE_URL: &str = "https://example.com/a";
const PROXY: &str = "203.0.113.5:8080";
const CURSOR: &str = "9f2c:262140";
const HTTP_403: &str = "http_403";
const BLOCKED_MESSAGE: &str = "blocked on every browser";
const EVERY_FAILED: &str = "every attempt failed";
const TIMED_OUT_SUFFIX: &str = " (timed out)";
const WEB_FETCH_CODE: &str = "WebFetchFailed";
const WEB_FETCH_STATUS: u16 = 502;
const WEB_FETCH_EXIT: u8 = 24;
const BAD_URL: &str = "https://example.invalid/missing";
const ERROR_CODE: &str = "NotFound";
const ERROR_MESSAGE: &str = "page not found";
const PAGE_TEXT: &str = "- heading \"Example\" [level=1]\n- paragraph: \"…\"";

const PAGE_YAML: &str = r#"url: "https://example.com/a"
final_url: "https://example.com/a"
status: 200
title: "Example"
content_type: page
engine: fingerprint_chromium
build: "fingerprint_chromium 142.0.7444.175 (01ARZ3NDEKTSV4RRFFQ69G5FAV)"
proxy: "203.0.113.5:8080"
attempts:
  - engine: fingerprint_chromium
    outcome: ok
    ms: 2310
total_bytes: 412345
text_truncated: false
next_cursor: "9f2c:262140"
snapshot: |
  - heading "Example" [level=1]
  - paragraph: "…"
"#;

const PDF_YAML: &str = r#"url: "https://example.com/a.pdf"
final_url: "https://example.com/a.pdf"
title: "Doc"
content_type: pdf
engine: fingerprint_chromium
build: "fingerprint_chromium 142.0.7444.175 (01ARZ3NDEKTSV4RRFFQ69G5FAV)"
attempts:
  - engine: fingerprint_chromium
    outcome: ok
    ms: 10
total_bytes: 20
text_truncated: false
text: |
  hello
"#;

const BLOCKED_YAML: &str = r#"url: "https://example.com/a"
final_url: "https://example.com/a"
title: "Blocked"
content_type: page
engine: camoufox
build: "camoufox 135 (01ARZ3NDEKTSV4RRFFQ69G5FAV)"
attempts:
  - engine: fingerprint_chromium
    outcome: blocked
    reason: http_403
    ms: 400
  - engine: camoufox
    outcome: failed
    code: "launch_error"
    message: "could not start"
    ms: 12
total_bytes: 0
text_truncated: false
snapshot: |
"#;

const OMITTED_YAML: &str = r#"url: "https://example.com/b"
final_url: "https://example.com/b"
title: "Bare"
content_type: page
engine: system
build: "system 1 (01ARZ3NDEKTSV4RRFFQ69G5FAV)"
attempts: []
total_bytes: 0
text_truncated: false
snapshot: |
"#;

const KEPT_YAML: &str = r#"url: "https://example.com/a"
final_url: "https://example.com/a"
title: "Kept"
content_type: page
engine: fingerprint_chromium
build: "fingerprint_chromium 142.0.7444.175 (01ARZ3NDEKTSV4RRFFQ69G5FAV)"
attempts: []
total_bytes: 1
text_truncated: false
instance_id: "01ARZ3NDEKTSV4RRFFQ69G5FAW"
tab_id: "01ARZ3NDEKTSV4RRFFQ69G5FAX"
snapshot: |
  kept
"#;

const SEARCH_YAML: &str = r#"query: "tokio select"
engine: duckduckgo
browser: camoufox
attempts: []
results:
  - title: "tokio::select - Rust"
    url: "https://docs.rs/tokio/latest/tokio/macro.select.html"
    snippet: "Waits on multiple concurrent branches…"
"#;

#[test_case(page_result(), PAGE_YAML; "page with next cursor")]
#[test_case(pdf_result(), PDF_YAML; "pdf")]
#[test_case(blocked_result(), BLOCKED_YAML; "blocked attempt")]
#[test_case(omitted_result(), OMITTED_YAML; "none fields omitted")]
#[test_case(kept_result(), KEPT_YAML; "kept tab")]
fn render_fetch_yaml(result: FetchResult, expected: &str) {
    assert_eq!(render_fetch(&result).unwrap(), expected);
    assert!(BLOCKED_YAML.contains(HTTP_403));
}

#[test]
fn strings_are_json_quoted() {
    let mut result = omitted_result();
    result.title = "say \"hi\"".into();
    let yaml = render_fetch(&result).unwrap();
    let quoted = serde_json::to_string("say \"hi\"").unwrap();

    assert!(yaml.contains(&format!("title: {quoted}")));
}

#[test]
fn render_fetch_many_joins_ok_and_error() {
    let many = FetchManyResult {
        results: vec![
            FetchManyItem::Ok {
                result: Box::new(page_result()),
            },
            FetchManyItem::Error {
                url: BAD_URL.into(),
                code: ERROR_CODE.into(),
                message: ERROR_MESSAGE.into(),
            },
        ],
    };
    let expected = format!(
        "status: {STATUS_OK}\n{PAGE_YAML}---\nstatus: {STATUS_ERROR}\nurl: {}\ncode: {}\nmessage: {}\n",
        serde_json::to_string(BAD_URL).unwrap(),
        serde_json::to_string(ERROR_CODE).unwrap(),
        serde_json::to_string(ERROR_MESSAGE).unwrap(),
    );

    assert_eq!(render_fetch_many(&many).unwrap(), expected);
}

#[test]
fn render_search_yaml() {
    let result = SearchResult {
        query: "tokio select".into(),
        engine: SearchEngine::Duckduckgo,
        browser: BuildSource::Camoufox,
        proxy: None,
        attempts: Vec::new(),
        results: vec![SearchHit {
            title: "tokio::select - Rust".into(),
            url: "https://docs.rs/tokio/latest/tokio/macro.select.html".into(),
            snippet: "Waits on multiple concurrent branches…".into(),
        }],
    };

    assert_eq!(render_search(&result).unwrap(), SEARCH_YAML);
    assert!(!SEARCH_YAML.contains("proxy:"));
}

#[test]
fn fetch_many_ok_keeps_status_ok_beside_http_status() {
    let item = FetchManyItem::Ok {
        result: Box::new(page_result()),
    };
    let value = serde_json::to_value(&item).unwrap();

    assert_eq!(value["status"], STATUS_OK);
    assert_eq!(value["result"]["status"], 200);
    assert_eq!(
        serde_json::from_value::<FetchManyItem>(value).unwrap(),
        item
    );
}

#[test_case(BlockReason::Http403, HTTP_403; "http 403")]
#[test_case(BlockReason::Http429, "http_429"; "http 429")]
#[test_case(BlockReason::Http503, "http_503"; "http 503")]
#[test_case(BlockReason::Challenge, "challenge"; "challenge")]
#[test_case(BlockReason::Captcha, "captcha"; "captcha")]
#[test_case(BlockReason::CaptchaBudget, "captcha_budget"; "captcha budget")]
#[test_case(BlockReason::NoResultsMarkup, "no_results_markup"; "no results markup")]
fn block_reason_wire_name(reason: BlockReason, wire: &str) {
    assert_eq!(serde_json::to_value(reason).unwrap(), wire);
}

#[test_case(FETCH_OP, true; "fetch")]
#[test_case(FETCH_MANY_OP, true; "fetch many")]
#[test_case(SEARCH_OP, true; "search")]
#[test_case("tab.navigate", false; "other op")]
fn text_render_selects_web_ops(op: &str, present: bool) {
    assert_eq!(text_render(op).is_some(), present);
}

#[test]
fn text_render_fetch_matches_render_fetch() {
    let result = page_result();
    let value = serde_json::to_value(&result).unwrap();
    let render = text_render(FETCH_OP).unwrap();

    assert_eq!(render(&value).unwrap(), render_fetch(&result).unwrap());
}

#[test]
fn text_render_maps_serde_error_to_internal() {
    let render = text_render(FETCH_OP).unwrap();
    let error = render(&json!({})).unwrap_err();

    assert!(matches!(error, Error::Internal { .. }));
}

#[test_case(false, true, None, BLOCKED_MESSAGE; "blocked")]
#[test_case(true, true, None, "blocked on every browser (timed out)"; "blocked and timed out")]
#[test_case(false, false, Some("boom"), "boom"; "last failure")]
#[test_case(true, false, Some("boom"), "boom (timed out)"; "failure and timed out")]
#[test_case(false, false, None, EVERY_FAILED; "no failure")]
#[test_case(true, false, None, "every attempt failed (timed out)"; "timed out with no failure")]
fn web_fetch_failed_message(timed_out: bool, blocked: bool, failed: Option<&str>, expected: &str) {
    let mut attempts = Vec::new();
    if blocked {
        attempts.push(blocked_attempt());
    }
    if let Some(message) = failed {
        attempts.insert(
            0,
            Attempt {
                engine: BuildSource::Camoufox,
                result: AttemptOutcome::Failed {
                    code: "launch_error".into(),
                    message: "earlier".into(),
                },
                ms: 1,
            },
        );
        attempts.push(Attempt {
            engine: BuildSource::System,
            result: AttemptOutcome::Failed {
                code: "launch_error".into(),
                message: message.into(),
            },
            ms: 2,
        });
    } else if !blocked {
        attempts.push(Attempt {
            engine: BuildSource::System,
            result: AttemptOutcome::Skipped {
                reason: "not_installed".into(),
            },
            ms: 0,
        });
    }

    let error = Error::WebFetchFailed {
        timed_out,
        attempts,
    };

    assert_eq!(error.to_string(), expected);
    assert_eq!(error.code(), WEB_FETCH_CODE);
    assert_eq!(error.http_status(), WEB_FETCH_STATUS);
    assert_eq!(error.exit_code(), WEB_FETCH_EXIT);
    if timed_out {
        assert!(expected.ends_with(TIMED_OUT_SUFFIX));
    }
}

#[test]
fn web_fetch_failed_details_carry_attempts() {
    let attempts = vec![blocked_attempt()];
    let error = Error::WebFetchFailed {
        timed_out: true,
        attempts: attempts.clone(),
    };
    let body = error.body();

    assert_eq!(body.details["timed_out"], json!(true));
    assert_eq!(
        body.details["attempts"],
        serde_json::to_value(attempts).unwrap()
    );
}

fn page_result() -> FetchResult {
    FetchResult {
        url: PAGE_URL.into(),
        final_url: PAGE_URL.into(),
        status: Some(200),
        title: "Example".into(),
        content_type: ContentType::Page,
        engine: BuildSource::FingerprintChromium,
        build_id: BUILD_ID.parse().unwrap(),
        build_version: VERSION.into(),
        proxy: Some(PROXY.into()),
        captcha: None,
        attempts: vec![Attempt {
            engine: BuildSource::FingerprintChromium,
            result: AttemptOutcome::Ok,
            ms: 2310,
        }],
        text: PAGE_TEXT.into(),
        total_bytes: 412_345,
        text_truncated: false,
        next_cursor: Some(CURSOR.into()),
        instance_id: None,
        tab_id: None,
    }
}

fn pdf_result() -> FetchResult {
    FetchResult {
        url: "https://example.com/a.pdf".into(),
        final_url: "https://example.com/a.pdf".into(),
        status: None,
        title: "Doc".into(),
        content_type: ContentType::Pdf,
        engine: BuildSource::FingerprintChromium,
        build_id: BUILD_ID.parse().unwrap(),
        build_version: VERSION.into(),
        proxy: None,
        captcha: None,
        attempts: vec![Attempt {
            engine: BuildSource::FingerprintChromium,
            result: AttemptOutcome::Ok,
            ms: 10,
        }],
        text: "hello".into(),
        total_bytes: 20,
        text_truncated: false,
        next_cursor: None,
        instance_id: None,
        tab_id: None,
    }
}

fn blocked_result() -> FetchResult {
    FetchResult {
        url: PAGE_URL.into(),
        final_url: PAGE_URL.into(),
        status: None,
        title: "Blocked".into(),
        content_type: ContentType::Page,
        engine: BuildSource::Camoufox,
        build_id: BUILD_ID.parse().unwrap(),
        build_version: "135".into(),
        proxy: None,
        captcha: None,
        attempts: vec![blocked_attempt(), failed_attempt()],
        text: String::new(),
        total_bytes: 0,
        text_truncated: false,
        next_cursor: None,
        instance_id: None,
        tab_id: None,
    }
}

fn omitted_result() -> FetchResult {
    FetchResult {
        url: "https://example.com/b".into(),
        final_url: "https://example.com/b".into(),
        status: None,
        title: "Bare".into(),
        content_type: ContentType::Page,
        engine: BuildSource::System,
        build_id: BUILD_ID.parse().unwrap(),
        build_version: "1".into(),
        proxy: None,
        captcha: None,
        attempts: Vec::new(),
        text: String::new(),
        total_bytes: 0,
        text_truncated: false,
        next_cursor: None,
        instance_id: None,
        tab_id: None,
    }
}

fn kept_result() -> FetchResult {
    FetchResult {
        url: PAGE_URL.into(),
        final_url: PAGE_URL.into(),
        status: None,
        title: "Kept".into(),
        content_type: ContentType::Page,
        engine: BuildSource::FingerprintChromium,
        build_id: BUILD_ID.parse().unwrap(),
        build_version: VERSION.into(),
        proxy: None,
        captcha: None,
        attempts: Vec::new(),
        text: "kept".into(),
        total_bytes: 1,
        text_truncated: false,
        next_cursor: None,
        instance_id: Some(INSTANCE_ID.parse().unwrap()),
        tab_id: Some(TAB_ID.parse().unwrap()),
    }
}

fn blocked_attempt() -> Attempt {
    Attempt {
        engine: BuildSource::FingerprintChromium,
        result: AttemptOutcome::Blocked {
            reason: BlockReason::Http403,
        },
        ms: 400,
    }
}

fn failed_attempt() -> Attempt {
    Attempt {
        engine: BuildSource::Camoufox,
        result: AttemptOutcome::Failed {
            code: "launch_error".into(),
            message: "could not start".into(),
        },
        ms: 12,
    }
}
