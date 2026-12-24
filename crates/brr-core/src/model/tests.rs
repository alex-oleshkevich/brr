use std::{cmp::Ordering, collections::BTreeMap};

use serde_json::json;
use test_case::test_case;

use super::{ProfileSettings, WebRtcPolicy, compare_versions};
use crate::Error;

fn invalid_field(settings: &ProfileSettings) -> Option<String> {
    match settings.validate() {
        Err(Error::InvalidArgument { field, .. }) => Some(field),
        _ => None,
    }
}

#[test]
fn m1_template_settings_still_decode() {
    let settings: ProfileSettings = serde_json::from_value(
        json!({"build": {"channel": "chrome:stable"}, "display": "headless"}),
    )
    .unwrap();

    assert_eq!(settings.webrtc, WebRtcPolicy::Default);
    assert!(settings.prefs.is_empty());
    assert_eq!(settings.proxy, None);
    assert_eq!(settings, ProfileSettings::default());
    assert_eq!(settings.validate(), Ok(()));
}

#[test_case("")]
#[test_case(&"k".repeat(201))]
fn validate_rejects_bad_pref_keys(key: &str) {
    let settings = ProfileSettings {
        prefs: BTreeMap::from([(key.to_string(), json!(1))]),
        ..ProfileSettings::default()
    };

    assert_eq!(invalid_field(&settings).as_deref(), Some("settings.prefs"));
}

#[test_case("152.0.10", "152.0.9", Ordering::Greater)]
#[test_case("1.2", "1.2.0", Ordering::Equal)]
#[test_case("1.2", "1.10", Ordering::Less)]
#[test_case("1.x", "1.0", Ordering::Equal)]
#[test_case("2", "1.9.9", Ordering::Greater)]
fn compare_versions_orders(a: &str, b: &str, expected: Ordering) {
    assert_eq!(compare_versions(a, b), expected);
    assert_eq!(compare_versions(b, a), expected.reverse());
}
