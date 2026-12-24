use serde_json::{Value, json};
use test_case::test_case;

use super::{CaptureParams, ColorScheme, OneshotKind, ResourceType, ResourceTypes, ReturnMode};
use crate::{Error, Size};

const HTML: &str = "<h1>hi</h1>";

fn params(extra: Value) -> CaptureParams {
    let mut base = json!({"url": "https://e.com"});
    base.as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());

    serde_json::from_value(base).unwrap()
}

fn invalid_field(params: &CaptureParams, kind: OneshotKind) -> Option<String> {
    match params.validate(kind) {
        Err(Error::InvalidArgument { field, .. }) => Some(field),
        _ => None,
    }
}

#[test]
fn query_and_body_forms_agree() {
    let query: CaptureParams = serde_json::from_value(json!({
        "url": "https://e.com", "screen": "800x600", "theme": "dark", "full_page": true,
        "block": "image,font", "headers": "{\"X-A\":\"1\"}", "return": "url"
    }))
    .unwrap();
    let body: CaptureParams = serde_json::from_value(json!({
        "url": "https://e.com", "screen": {"width": 800, "height": 600}, "theme": "dark",
        "full_page": true, "block": ["image", "font"], "headers": {"X-A": "1"}, "return": "url"
    }))
    .unwrap();

    assert_eq!(
        query.screen(),
        Size {
            width: 800,
            height: 600
        }
    );
    assert_eq!(query.theme, Some(ColorScheme::Dark));
    assert_eq!(
        query.block,
        Some(ResourceTypes(vec![ResourceType::Image, ResourceType::Font]))
    );
    assert_eq!(query.headers.as_ref().unwrap().0["X-A"], "1");
    assert_eq!(query.return_mode, Some(ReturnMode::Url));
    assert_eq!(query, body);
}

#[test_case(json!({"url": "file:///etc/passwd"}), OneshotKind::Screenshot, "url"; "file url")]
#[test_case(json!({"url": "e.com"}), OneshotKind::Screenshot, "url"; "no scheme")]
fn validate_rejects(extra: Value, kind: OneshotKind, field: &str) {
    assert_eq!(invalid_field(&params(extra), kind).as_deref(), Some(field));
}

#[test_case(json!({"url": null}), "url"; "neither url nor html")]
#[test_case(json!({"html": HTML}), "html"; "both url and html")]
#[test_case(json!({"url": null, "html": ""}), "html"; "empty html")]
fn validate_rejects_a_bad_source(extra: Value, field: &str) {
    assert_eq!(
        invalid_field(&params(extra), OneshotKind::Screenshot).as_deref(),
        Some(field)
    );
}
