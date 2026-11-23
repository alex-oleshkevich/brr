use std::time::{Duration, Instant};

use brr_core::{
    BuildId, BuildSource, Error,
    web::{ContentType, FetchResult},
};
use test_case::test_case;

use super::{CACHE_MAX_BYTES, CACHE_MAX_ENTRIES, CURSOR_FIELD, Cache};

const URL: &str = "https://example.com/a";
const VERSION: &str = "142.0.0.0";
const PAGE_BYTES: usize = 64;
const TTL: Duration = Duration::from_secs(600);
const LINE: &str = "- paragraph: \"some words\"\n";
// Three bytes, so a page limit of PAGE_BYTES falls inside a char.
const MULTIBYTE: &str = "€";

fn result(text: String) -> FetchResult {
    FetchResult {
        url: URL.to_owned(),
        final_url: URL.to_owned(),
        status: Some(200),
        title: String::new(),
        content_type: ContentType::Page,
        engine: BuildSource::FingerprintChromium,
        build_id: BuildId::new(),
        build_version: VERSION.to_owned(),
        proxy: None,
        captcha: None,
        attempts: Vec::new(),
        total_bytes: u32::try_from(text.len()).unwrap(),
        text,
        text_truncated: false,
        next_cursor: None,
        instance_id: None,
        tab_id: None,
    }
}

// Every page of `text`, the first from first_page and the rest by cursor.
fn pages(cache: &Cache, text: &str, now: Instant) -> Vec<String> {
    let first = cache.first_page(result(text.to_owned()), PAGE_BYTES, TTL, now);
    let mut cursor = first.next_cursor.clone();
    let mut pages = vec![first.text];

    while let Some(next) = cursor {
        let page = cache.page(&next, PAGE_BYTES, TTL, now).unwrap();
        assert!(page.attempts.is_empty());
        cursor = page.next_cursor.clone();
        pages.push(page.text);
    }

    pages
}

fn cursor_error(error: Error) -> String {
    match error {
        Error::InvalidArgument { field, .. } => field,
        other => panic!("unexpected error {other:?}"),
    }
}

#[test]
fn pages_end_at_newlines() {
    let cache = Cache::default();
    let text = LINE.repeat(10);

    let pages = pages(&cache, &text, Instant::now());

    assert!(pages.len() > 1);
    for page in &pages {
        assert!(page.len() <= PAGE_BYTES);
        assert!(page.ends_with('\n'));
    }
    assert_eq!(pages.concat(), text);
}

#[test_case("x"; "ascii")]
#[test_case(MULTIBYTE; "multibyte")]
fn long_line_splits_on_char_boundary(unit: &str) {
    let cache = Cache::default();
    let text = unit.repeat(PAGE_BYTES * 3 + 1);

    let pages = pages(&cache, &text, Instant::now());

    assert!(pages.len() > 1);
    assert!(pages.iter().all(|page| page.len() <= PAGE_BYTES));
    assert_eq!(pages.concat(), text);
}

#[test]
fn single_page_is_not_cached() {
    let cache = Cache::default();

    let first = cache.first_page(result(LINE.to_owned()), PAGE_BYTES, TTL, Instant::now());

    assert_eq!(first.next_cursor, None);
    assert!(cache.lock().is_empty());
}

#[test_case(TTL + Duration::from_secs(1); "expired")]
#[test_case(Duration::ZERO; "fresh")]
fn cursor_ttl(age: Duration) {
    let cache = Cache::default();
    let now = Instant::now();
    let first = cache.first_page(result(LINE.repeat(10)), PAGE_BYTES, TTL, now);
    let cursor = first.next_cursor.unwrap();

    let next = cache.page(&cursor, PAGE_BYTES, TTL, now + age);

    match next {
        Ok(page) => assert!(age <= TTL, "{page:?}"),
        Err(error) => {
            assert!(age > TTL);
            assert_eq!(cursor_error(error), CURSOR_FIELD);
        }
    }
}

#[test_case("0123456789abcdef0123456789abcdef:10"; "unknown id")]
#[test_case("no cursor"; "malformed")]
fn unknown_cursor(cursor: &str) {
    let cache = Cache::default();

    let error = cache
        .page(cursor, PAGE_BYTES, TTL, Instant::now())
        .unwrap_err();

    assert_eq!(cursor_error(error), CURSOR_FIELD);
}

#[test]
fn oldest_entry_goes_beyond_count() {
    let cache = Cache::default();
    let now = Instant::now();
    let first = cache.first_page(result(LINE.repeat(10)), PAGE_BYTES, TTL, now);

    for _ in 0..CACHE_MAX_ENTRIES {
        cache.first_page(result(LINE.repeat(10)), PAGE_BYTES, TTL, now);
    }

    assert_eq!(cache.lock().len(), CACHE_MAX_ENTRIES);
    let evicted = cache.page(&first.next_cursor.unwrap(), PAGE_BYTES, TTL, now);
    assert_eq!(cursor_error(evicted.unwrap_err()), CURSOR_FIELD);
}

#[test]
fn oldest_entry_goes_beyond_bytes() {
    let cache = Cache::default();
    let now = Instant::now();
    let big = CACHE_MAX_BYTES / 3 + 1;
    let first = cache.first_page(result("x".repeat(big)), PAGE_BYTES, TTL, now);

    for _ in 0..2 {
        cache.first_page(result("x".repeat(big)), PAGE_BYTES, TTL, now);
    }

    assert_eq!(cache.lock().len(), 2);
    let evicted = cache.page(&first.next_cursor.unwrap(), PAGE_BYTES, TTL, now);
    assert_eq!(cursor_error(evicted.unwrap_err()), CURSOR_FIELD);
}
