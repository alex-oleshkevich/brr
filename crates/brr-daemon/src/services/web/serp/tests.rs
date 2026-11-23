use brr_core::Error;
use brr_core::web::{Recency, SearchEngine, SearchHit};
use serde_json::json;
use test_case::test_case;

use super::{
    BRAVE_CITE, BRAVE_NO_RESULTS, BRAVE_RESULT, BRAVE_SNIPPET, CHALLENGE_CLICKS,
    CHALLENGE_SELECTORS, CHALLENGE_TITLES, DDG_AD, DDG_NO_RESULTS, DDG_REGIONS, DDG_RESULT,
    GOOGLE_AD, GOOGLE_GOTO, GOOGLE_NO_RESULTS, GOOGLE_ORIGIN, GOOGLE_ROOT, challenge_script,
    extract_script, parse_extracted, url,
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
const GOOGLE_WEEK_DE: &str = "https://www.google.com/search?q=tokio&num=10&hl=en&tbs=qdr:w&gl=de";
const DDG_WEEK_DE: &str = "https://duckduckgo.com/?q=tokio&df=w&kl=de-de";
const BRAVE_WEEK_DE: &str = "https://search.brave.com/search?q=tokio&tf=pw&country=de";

#[test_case(SearchEngine::Google, GOOGLE_WEEK_DE; "google")]
#[test_case(SearchEngine::Duckduckgo, DDG_WEEK_DE; "duckduckgo")]
#[test_case(SearchEngine::Brave, BRAVE_WEEK_DE; "brave")]
fn url_matches_week_de(engine: SearchEngine, expected: &str) {
    assert_eq!(
        url(engine, QUERY, Some(Recency::Week), Some("de"), None, LIMIT),
        expected
    );
}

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

#[test_case(SearchEngine::Google, Some(Recency::Week), None, "gl="; "google omits gl")]
#[test_case(SearchEngine::Duckduckgo, Some(Recency::Week), None, "kl="; "duckduckgo omits kl")]
#[test_case(SearchEngine::Brave, Some(Recency::Week), None, "country="; "brave omits country")]
#[test_case(SearchEngine::Google, None, Some("de"), "tbs="; "google omits tbs")]
#[test_case(SearchEngine::Duckduckgo, None, Some("de"), "df="; "duckduckgo omits df")]
#[test_case(SearchEngine::Brave, None, Some("de"), "tf="; "brave omits tf")]
fn url_omits_an_unset_filter(
    engine: SearchEngine,
    recency: Option<Recency>,
    region: Option<&str>,
    absent: &str,
) {
    let built = url(engine, QUERY, recency, region, None, LIMIT);

    assert!(!built.contains(absent), "{built}");
}

#[test_case("us", "https://duckduckgo.com/?q=tokio&kl=us-en"; "us")]
#[test_case("de", "https://duckduckgo.com/?q=tokio&kl=de-de"; "de")]
#[test_case("GB", "https://duckduckgo.com/?q=tokio&kl=uk-en"; "gb")]
#[test_case("fr", "https://duckduckgo.com/?q=tokio&kl=fr-fr"; "fr")]
fn url_maps_duckduckgo_regions(region: &str, expected: &str) {
    assert_eq!(
        url(
            SearchEngine::Duckduckgo,
            QUERY,
            None,
            Some(region),
            None,
            LIMIT
        ),
        expected
    );
}

#[test]
fn url_omits_kl_for_an_unknown_region() {
    let built = url(
        SearchEngine::Duckduckgo,
        QUERY,
        Some(Recency::Week),
        Some("zz"),
        None,
        LIMIT,
    );

    assert!(built.contains("df=w"), "{built}");
    assert!(!built.contains("kl="), "{built}");
}

#[test]
fn url_passes_an_unknown_region_through_on_google_and_brave() {
    let google = url(SearchEngine::Google, QUERY, None, Some("ZZ"), None, LIMIT);
    let brave = url(SearchEngine::Brave, QUERY, None, Some("ZZ"), None, LIMIT);

    assert!(google.contains("gl=zz"), "{google}");
    assert!(brave.contains("country=zz"), "{brave}");
}

#[test_case(SearchEngine::Google, "https://www.google.com/search?q=tokio&num=10&hl=en"; "google")]
#[test_case(SearchEngine::Duckduckgo, "https://duckduckgo.com/?q=tokio"; "duckduckgo")]
#[test_case(SearchEngine::Brave, "https://search.brave.com/search?q=tokio"; "brave")]
fn url_without_filters(engine: SearchEngine, expected: &str) {
    assert_eq!(url(engine, QUERY, None, None, None, LIMIT), expected);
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

#[test_case(None, "hl=en"; "default")]
#[test_case(Some("de-DE"), "hl=de"; "hyphenated")]
#[test_case(Some("pt_BR"), "hl=pt"; "underscore")]
#[test_case(Some("EN"), "hl=en"; "upper")]
fn url_uses_the_language_subtag(locale: Option<&str>, expected: &str) {
    let built = url(SearchEngine::Google, QUERY, None, None, locale, LIMIT);

    assert!(built.contains(expected), "{built}");
}

#[test]
fn url_does_not_send_language_to_duckduckgo_or_brave() {
    let ddg = url(
        SearchEngine::Duckduckgo,
        QUERY,
        None,
        Some("de"),
        Some("de-DE"),
        LIMIT,
    );
    let brave = url(
        SearchEngine::Brave,
        QUERY,
        None,
        Some("de"),
        Some("fr-FR"),
        LIMIT,
    );

    assert!(!ddg.contains("hl="), "{ddg}");
    assert!(!brave.contains("hl="), "{brave}");
    assert!(ddg.contains("kl=de-de"), "{ddg}");
}

#[test]
fn url_puts_the_limit_on_google_only() {
    let google = url(SearchEngine::Google, QUERY, None, None, None, 30);
    let ddg = url(SearchEngine::Duckduckgo, QUERY, None, None, None, 30);

    assert!(google.contains("num=30"), "{google}");
    assert!(!ddg.contains("num="), "{ddg}");
}

#[test_case(SearchEngine::Google)]
#[test_case(SearchEngine::Duckduckgo)]
#[test_case(SearchEngine::Brave)]
fn url_region_is_case_insensitive(engine: SearchEngine) {
    let lower = url(engine, QUERY, Some(Recency::Week), Some("de"), None, LIMIT);
    let upper = url(engine, QUERY, Some(Recency::Week), Some("DE"), None, LIMIT);

    assert_eq!(lower, upper);
}

#[test]
fn challenge_script_lists_every_marker() {
    let script = challenge_script();

    for marker in CHALLENGE_TITLES.iter().chain(CHALLENGE_SELECTORS) {
        assert!(script.contains(marker), "{marker} missing from {script}");
    }
    assert!(script.contains("document.title"));
    assert!(script.contains("querySelector"));
    assert!(script.contains("return true"));
    assert!(script.contains("return false"));
}

#[test_case(
    SearchEngine::Google,
    GOOGLE_ROOT,
    GOOGLE_AD,
    GOOGLE_NO_RESULTS;
    "google"
)]
#[test_case(
    SearchEngine::Duckduckgo,
    DDG_RESULT,
    DDG_AD,
    DDG_NO_RESULTS;
    "duckduckgo"
)]
#[test_case(
    SearchEngine::Brave,
    BRAVE_RESULT,
    BRAVE_SNIPPET,
    BRAVE_NO_RESULTS;
    "brave"
)]
fn extract_script_embeds_selectors(
    engine: SearchEngine,
    scan: &str,
    extra: &str,
    no_results: &str,
) {
    let script = extract_script(engine, 17);

    assert!(script.contains("const limit = 17;"), "{script}");
    assert!(script.contains(scan), "{script}");
    assert!(script.contains(extra), "{script}");
    assert!(script.contains(no_results), "{script}");
    assert!(script.contains("/url?"), "{script}");
    assert!(script.contains("uddg="), "{script}");
    assert!(script.contains("no_results"), "{script}");
    assert!(!script.contains("%%"), "{script}");
    assert!(script.contains(GOOGLE_ORIGIN), "{script}");
    assert!(script.contains(BRAVE_CITE), "{script}");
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
fn ddg_regions_are_sorted_unique_iso_codes() {
    let mut previous = "";
    for (iso, kl) in DDG_REGIONS {
        assert_eq!(iso.len(), 2, "{iso}");
        assert!(iso.chars().all(|c| c.is_ascii_lowercase()), "{iso}");
        assert!(previous < *iso, "{previous} then {iso}");
        assert!(kl.contains('-'), "{kl}");
        previous = iso;
    }
    assert_eq!(DDG_REGIONS.len(), 55);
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

#[test]
fn parse_extracted_keeps_order_and_ignores_extra_fields() {
    let value = json!({
        "results": [
            {"title": "a", "url": "https://a.example", "snippet": "", "rank": 1},
            {"title": "b", "url": "https://b.example", "snippet": "s"}
        ],
        "no_results": true,
        "engine": "google"
    });

    let (hits, no_results) = parse_extracted(value).unwrap();

    assert!(no_results);
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].title, "a");
    assert_eq!(hits[1].url, "https://b.example");
    assert_eq!(hits[0].snippet, "");
}

#[test]
fn parse_extracted_allows_an_empty_list_without_the_marker() {
    let (hits, no_results) = parse_extracted(json!({"results": [], "no_results": false})).unwrap();

    assert!(hits.is_empty());
    assert!(!no_results);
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
