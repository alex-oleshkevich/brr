use super::markdown;

const ARTICLE_HTML: &str = include_str!("fixtures/article.html");
const URL: &str = "https://ex.com/a";

fn nested_spans(depth: usize) -> String {
    format!("{}x{}", "<span>".repeat(depth), "</span>".repeat(depth))
}

#[test]
fn article() {
    let md = markdown(ARTICLE_HTML, URL).unwrap();

    assert!(md.starts_with("# Why Small Browsers Win\n\n"), "{md}");
    assert!(
        md.contains("Running a browser for every task is wasteful."),
        "{md}"
    );
    assert!(md.contains("Throughput comes from reuse"), "{md}");
    assert!(!md.contains("Popular posts"), "{md}");
    assert!(!md.contains("Subscribe to the newsletter"), "{md}");
    assert!(md.contains("https://ex.com/b"), "{md}");
}

// 100 000 levels is well past what an 8 MiB stack survives unflattened.
#[test]
fn extreme_nesting_does_not_abort() {
    let md = markdown(&nested_spans(100_000), URL).unwrap();

    assert!(md.contains('x'), "{md}");
}
