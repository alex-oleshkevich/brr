pub(super) const MAX_RESTORED_TABS: usize = 50;

const INTERNAL_PREFIXES: [&str; 6] = [
    "about:",
    "chrome:",
    "chrome-error:",
    "chrome-extension:",
    "data:",
    "devtools:",
];

pub(super) fn restorable_urls<'a>(urls: impl Iterator<Item = &'a str>) -> Vec<String> {
    urls.filter(|url| {
        !INTERNAL_PREFIXES
            .iter()
            .any(|prefix| url.starts_with(prefix))
    })
    .take(MAX_RESTORED_TABS)
    .map(str::to_owned)
    .collect()
}
