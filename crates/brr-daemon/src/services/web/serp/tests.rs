use brr_core::Error;
use brr_core::web::{Recency, SearchEngine, SearchHit};
use serde_json::json;
use test_case::test_case;

use super::{
    CHALLENGE_CLICKS, CHALLENGE_SELECTORS, GOOGLE_GOTO, GOOGLE_ORIGIN, parse_extracted, url,
};

// Paths are relative to the brr-daemon crate. Browser integration (not run here): serve the
// fixture, evaluate extract_script(engine, FIXTURE_LIMIT), and assert parse_extracted equals
// (EXPECTED_*, no_results). Challenge pages: duckduckgo-challenge.html matches the anomaly-modal
// selector; brave-challenge.html matches .captcha-wrapper. challenge_script() is the expression.
const WRAPPED_DOCS: &str = "https%3A%2F%2Fdocs.rs%2Ftokio%2Flatest%2Ftokio%2Fmacro.select.html";
const BRAVE_CLOAKED: &str = "/go/v1#";
pub const FIXTURE_LIMIT: u32 = 10;
pub const GOOGLE_FIXTURE: &str = "tests/fixtures/serp/google.html";
pub const GOOGLE_EMPTY_FIXTURE: &str = "tests/fixtures/serp/google-empty.html";
pub const DUCKDUCKGO_FIXTURE: &str = "tests/fixtures/serp/duckduckgo.html";
pub const DUCKDUCKGO_EMPTY_FIXTURE: &str = "tests/fixtures/serp/duckduckgo-empty.html";
pub const BRAVE_FIXTURE: &str = "tests/fixtures/serp/brave.html";
pub const BRAVE_EMPTY_FIXTURE: &str = "tests/fixtures/serp/brave-empty.html";
pub const FIXTURE_AD_URL: &str = "https://ads.example/sponsored";

// First organic href is redirect-wrapped on every engine and unwraps to this URL.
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

pub const EXPECTED_GOOGLE: &[(&str, &str, &str)] = ORGANIC;
pub const EXPECTED_DUCKDUCKGO: &[(&str, &str, &str)] = ORGANIC;
pub const EXPECTED_BRAVE: &[(&str, &str, &str)] = ORGANIC;
pub const EXPECTED_ORGANIC_NO_RESULTS: bool = false;
pub const EXPECTED_GOOGLE_EMPTY: &[(&str, &str, &str)] = &[];
pub const EXPECTED_DUCKDUCKGO_EMPTY: &[(&str, &str, &str)] = &[];
pub const EXPECTED_BRAVE_EMPTY: &[(&str, &str, &str)] = &[];
pub const EXPECTED_EMPTY_NO_RESULTS: bool = true;

const QUERY: &str = "tokio";
const LIMIT: u32 = 10;

#[test_case(SearchEngine::Google, Recency::Day, "tbs=qdr:d&gl=de"; "google day")]
#[test_case(SearchEngine::Google, Recency::Week, "tbs=qdr:w&gl=de"; "google week")]
#[test_case(SearchEngine::Google, Recency::Month, "tbs=qdr:m&gl=de"; "google month")]
#[test_case(SearchEngine::Google, Recency::Year, "tbs=qdr:y&gl=de"; "google year")]
#[test_case(SearchEngine::Duckduckgo, Recency::Day, "df=d&kl=de-de"; "duckduckgo day")]
#[test_case(SearchEngine::Duckduckgo, Recency::Week, "df=w&kl=de-de"; "duckduckgo week")]
#[test_case(SearchEngine::Duckduckgo, Recency::Month, "df=m&kl=de-de"; "duckduckgo month")]
#[test_case(SearchEngine::Duckduckgo, Recency::Year, "df=y&kl=de-de"; "duckduckgo year")]
#[test_case(SearchEngine::Brave, Recency::Day, "tf=pd&country=de"; "brave day")]
#[test_case(SearchEngine::Brave, Recency::Week, "tf=pw&country=de"; "brave week")]
#[test_case(SearchEngine::Brave, Recency::Month, "tf=pm&country=de"; "brave month")]
#[test_case(SearchEngine::Brave, Recency::Year, "tf=py&country=de"; "brave year")]
fn url_emits_recency_and_region(engine: SearchEngine, recency: Recency, expected: &str) {
    let built = url(engine, QUERY, Some(recency), Some("de"), None, LIMIT);

    assert!(built.contains(expected), "{built}");
}

#[test_case(SearchEngine::Google, "tokio select", "tokio%20select"; "space")]
#[test_case(SearchEngine::Google, "a&b=c", "a%26b%3Dc"; "reserved")]
#[test_case(SearchEngine::Duckduckgo, "café", "caf%C3%A9"; "unicode")]
#[test_case(SearchEngine::Brave, "東京", "%E6%9D%B1%E4%BA%AC"; "cjk")]
#[test_case(SearchEngine::Google, "a-b_c.d~e", "a-b_c.d~e"; "unreserved")]
fn url_encodes_the_query(engine: SearchEngine, query: &str, encoded: &str) {
    let built = url(engine, query, None, None, None, LIMIT);

    assert!(built.contains(&format!("?q={encoded}")), "{built}");
}

#[test]
fn challenge_markers_occur_in_the_captured_pages() {
    let ddg = include_str!("../../../../tests/fixtures/serp/duckduckgo-challenge.html");
    let brave = include_str!("../../../../tests/fixtures/serp/brave-challenge.html");

    assert!(ddg.contains("data-testid=\"anomaly-modal\""));
    assert!(brave.contains("captcha-wrapper"));
    assert!(
        CHALLENGE_SELECTORS
            .iter()
            .any(|selector| selector.contains("anomaly-modal"))
    );
    assert!(
        CHALLENGE_SELECTORS
            .iter()
            .any(|selector| selector.contains("captcha-wrapper"))
    );
}

#[test]
fn brave_challenge_has_the_verify_button() {
    let brave = include_str!("../../../../tests/fixtures/serp/brave-challenge.html");

    assert!(brave.contains("pow-captcha"));
    assert!(brave.contains("<span class=\"svelte-na4a2u\">Verify</span>"));
    assert!(
        CHALLENGE_CLICKS
            .iter()
            .any(|selector| selector.contains("Verify"))
    );
}

#[test]
fn real_google_links_are_relative_gotos() {
    let google = include_str!("../../../../tests/fixtures/serp/google-real.html");
    let relative = GOOGLE_GOTO.trim_start_matches(GOOGLE_ORIGIN);

    assert!(google.contains(&format!("href=\"{relative}url=")));
    assert!(google.contains("id=\"search\""));
    assert!(google.contains("<h3"));
}

#[test]
fn organic_fixtures_use_the_extract_selectors() {
    let google = include_str!("../../../../tests/fixtures/serp/google.html");
    let ddg = include_str!("../../../../tests/fixtures/serp/duckduckgo.html");
    let brave = include_str!("../../../../tests/fixtures/serp/brave.html");
    let google_empty = include_str!("../../../../tests/fixtures/serp/google-empty.html");
    let ddg_empty = include_str!("../../../../tests/fixtures/serp/duckduckgo-empty.html");
    let brave_empty = include_str!("../../../../tests/fixtures/serp/brave-empty.html");

    assert_organic(GOOGLE_FIXTURE, google, EXPECTED_GOOGLE);
    assert_organic(DUCKDUCKGO_FIXTURE, ddg, EXPECTED_DUCKDUCKGO);
    assert_cloaked(BRAVE_FIXTURE, brave, EXPECTED_BRAVE);
    assert!(google.contains("id=\"search\""), "{GOOGLE_FIXTURE}");
    assert!(google.contains("VwiC3b"), "{GOOGLE_FIXTURE}");
    assert!(google.contains("data-sncf"), "{GOOGLE_FIXTURE}");
    assert!(google.contains("data-text-ad"), "{GOOGLE_FIXTURE}");
    assert!(
        ddg.contains("data-testid=\"result-title-a\""),
        "{DUCKDUCKGO_FIXTURE}"
    );
    assert!(
        ddg.contains("data-result=\"snippet\""),
        "{DUCKDUCKGO_FIXTURE}"
    );
    assert!(ddg.contains("uddg="), "{DUCKDUCKGO_FIXTURE}");
    assert!(brave.contains("data-type=\"web\""), "{BRAVE_FIXTURE}");
    assert!(brave.contains("search-snippet-title"), "{BRAVE_FIXTURE}");
    assert!(brave.contains("generic-snippet"), "{BRAVE_FIXTURE}");
    assert!(
        brave.contains("cite class=\"snippet-url\""),
        "{BRAVE_FIXTURE}"
    );
    assert_eq!(
        google.contains("id=\"topstuff\""),
        EXPECTED_ORGANIC_NO_RESULTS
    );
    assert_eq!(
        google_empty.contains("class=\"med\""),
        EXPECTED_EMPTY_NO_RESULTS
    );
    assert_eq!(
        ddg_empty.contains("data-testid=\"no-results\""),
        EXPECTED_EMPTY_NO_RESULTS
    );
    assert_eq!(
        brave_empty.contains("class=\"no-results\""),
        EXPECTED_EMPTY_NO_RESULTS
    );
    assert_empty(GOOGLE_EMPTY_FIXTURE, google_empty, EXPECTED_GOOGLE_EMPTY);
    assert_empty(
        DUCKDUCKGO_EMPTY_FIXTURE,
        ddg_empty,
        EXPECTED_DUCKDUCKGO_EMPTY,
    );
    assert_empty(BRAVE_EMPTY_FIXTURE, brave_empty, EXPECTED_BRAVE_EMPTY);
}

fn assert_organic(path: &str, html: &str, expected: &[(&str, &str, &str)]) {
    assert!(html.contains(FIXTURE_AD_URL), "{path}");
    assert!(html.contains(WRAPPED_DOCS), "{path}");
    assert!(expected.len() <= FIXTURE_LIMIT as usize, "{path}");
    assert!(
        !expected
            .iter()
            .any(|(_, hit_url, _)| *hit_url == FIXTURE_AD_URL)
    );
    let wrapped = expected[0].1;
    for (title, hit_url, snippet) in expected {
        assert!(html.contains(title), "{path} missing {title}");
        assert!(html.contains(snippet), "{path} missing {snippet}");
        if *hit_url == wrapped {
            assert!(!html.contains(hit_url), "{path} should wrap {hit_url}");
        } else {
            assert!(html.contains(hit_url), "{path} missing {hit_url}");
        }
    }
}

// Every link is a /go/v1# token: no target URL is in the markup, only its cite breadcrumb.
fn assert_cloaked(path: &str, html: &str, expected: &[(&str, &str, &str)]) {
    assert!(html.contains(FIXTURE_AD_URL), "{path}");
    assert!(html.contains(BRAVE_CLOAKED), "{path}");
    for (title, hit_url, snippet) in expected {
        assert!(html.contains(title), "{path} missing {title}");
        assert!(html.contains(snippet), "{path} missing {snippet}");
        assert!(!html.contains(hit_url), "{path} should cloak {hit_url}");
    }
}

#[test]
fn real_brave_results_are_cloaked_web_snippets() {
    let brave = include_str!("../../../../tests/fixtures/serp/brave-real.html");

    assert!(brave.contains("data-type=\"web\""));
    assert!(!brave.contains("data-type=\"ad\""));
    assert!(brave.contains(&format!("href=\"{BRAVE_CLOAKED}")));
    assert!(brave.contains("<cite class=\"snippet-url"));
    assert!(brave.contains("search-snippet-title"));
}

fn assert_empty(path: &str, html: &str, expected: &[(&str, &str, &str)]) {
    assert!(expected.is_empty(), "{path}");
    assert!(!html.contains("tokio::select"), "{path}");
}

#[test]
fn parse_extracted_reads_hits_and_the_flag() {
    let (title, hit_url, snippet) = EXPECTED_GOOGLE[0];
    let value = json!({
        "results": [{"title": title, "url": hit_url, "snippet": snippet}],
        "no_results": false,
    });

    let (hits, no_results) = parse_extracted(value).unwrap();

    assert!(!no_results);
    assert_eq!(
        hits,
        vec![SearchHit {
            title: title.to_string(),
            url: hit_url.to_string(),
            snippet: snippet.to_string(),
        }]
    );
}

#[test_case(json!(null), "results"; "not an object")]
#[test_case(json!({"no_results": false}), "results"; "missing results")]
#[test_case(json!({"results": "x", "no_results": false}), "results"; "results not an array")]
#[test_case(json!({"results": [], "no_results": "no"}), "no_results"; "flag not a bool")]
#[test_case(json!({"results": [1], "no_results": false}), "results[0]"; "hit not an object")]
#[test_case(
    json!({"results": [{"url": "u", "snippet": "s"}], "no_results": false}),
    "results[0].title";
    "missing title"
)]
#[test_case(
    json!({"results": [{"title": "t", "snippet": "s"}], "no_results": false}),
    "results[0].url";
    "missing url"
)]
#[test_case(
    json!({"results": [{"title": "t", "url": "u"}], "no_results": true}),
    "results[0].snippet";
    "missing snippet"
)]
#[test_case(
    json!({"results": [{"title": 1, "url": "u", "snippet": "s"}], "no_results": false}),
    "results[0].title";
    "title not a string"
)]
fn parse_extracted_rejects(value: serde_json::Value, field: &str) {
    let Error::InvalidArgument { field: got, .. } = parse_extracted(value).unwrap_err() else {
        panic!("expected InvalidArgument");
    };

    assert_eq!(got, field);
}
