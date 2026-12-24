use std::time::Duration;

use brr_core::BuildSource;
use test_case::test_case;
use tokio::time::Instant;

use super::{MAX_SITES, REMEMBER_FOR, Sites};

const HOST: &str = "shop.example";
const OTHER_HOST: &str = "news.example";
const ORDER: [BuildSource; 3] = [
    BuildSource::FingerprintChromium,
    BuildSource::Camoufox,
    BuildSource::System,
];

#[test_case(BuildSource::FingerprintChromium, ORDER; "already first")]
#[test_case(
    BuildSource::System,
    [BuildSource::System, BuildSource::FingerprintChromium, BuildSource::Camoufox];
    "the rest keep their order"
)]
#[test_case(BuildSource::Brave, ORDER; "no longer configured")]
fn remembered_browser_goes_first(engine: BuildSource, expected: [BuildSource; 3]) {
    let sites = Sites::default();
    let now = Instant::now();

    sites.remember(HOST, engine, now);

    assert_eq!(sites.order(HOST, ORDER.to_vec(), now), expected);
    assert_eq!(sites.order(OTHER_HOST, ORDER.to_vec(), now), ORDER);
}

#[test]
fn the_latest_winner_replaces_the_earlier_one() {
    let sites = Sites::default();
    let now = Instant::now();

    sites.remember(HOST, BuildSource::System, now);
    sites.remember(HOST, BuildSource::Camoufox, now);

    assert_eq!(
        sites.order(HOST, ORDER.to_vec(), now)[0],
        BuildSource::Camoufox
    );
}

#[test_case(REMEMBER_FOR - Duration::from_secs(1), BuildSource::Camoufox; "kept")]
#[test_case(REMEMBER_FOR, BuildSource::FingerprintChromium; "expired")]
fn a_site_is_forgotten(age: Duration, first: BuildSource) {
    let sites = Sites::default();
    let now = Instant::now();

    sites.remember(HOST, BuildSource::Camoufox, now);

    assert_eq!(sites.order(HOST, ORDER.to_vec(), now + age)[0], first);
}

#[test]
fn the_oldest_site_makes_room() {
    let sites = Sites::default();
    let now = Instant::now();

    sites.remember(HOST, BuildSource::Camoufox, now);
    for n in 0..MAX_SITES {
        sites.remember(&format!("{n}.example"), BuildSource::Camoufox, now);
    }

    assert_eq!(sites.lock().len(), MAX_SITES);
    assert_eq!(sites.order(HOST, ORDER.to_vec(), now), ORDER);
}
