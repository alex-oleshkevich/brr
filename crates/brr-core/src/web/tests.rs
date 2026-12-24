use test_case::test_case;

use super::{Attempt, AttemptOutcome, BlockReason, ContentType, FetchResult, render_fetch};
use crate::BuildSource;

const BUILD_ID: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAV";
const INSTANCE_ID: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAW";
const TAB_ID: &str = "01ARZ3NDEKTSV4RRFFQ69G5FAX";
const VERSION: &str = "142.0.7444.175";
const PAGE_URL: &str = "https://example.com/a";
const PROXY: &str = "203.0.113.5:8080";
const CURSOR: &str = "9f2c:262140";
const HTTP_403: &str = "http_403";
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
