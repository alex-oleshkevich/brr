use base64::{Engine, engine::general_purpose::STANDARD};
use serde_json::json;
use test_case::test_case;

use super::{Plan, Printed, file_output, plan, written};
use crate::cli::args::OutputFile;
use crate::cli::format::render_list;

const MARKDOWN: &str = "# Example Domain\n";

#[test]
fn hostile_names_lose_their_escape_sequences() {
    let value = json!({"tabs": [{"id": "1", "title": "x", "url": "\u{1b}[31mhttp://x"}]});
    let Plan::List { group, .. } = plan(&value) else {
        panic!("expected a list");
    };

    assert!(!render_list(&[group], false).contains('\u{1b}'));
}

#[test]
fn a_nested_thing_shows_its_id_and_other_objects_dotted_keys() {
    let value = json!({
        "tab": {"id": "t1", "url": "https://x"},
        "adaptive": {"reserve_mb": {"camoufox": 600}},
        "tags": {}
    });
    let Plan::Record(mut fields) = plan(&value) else {
        panic!("expected a record");
    };
    fields.sort();

    let expected = [
        ("adaptive.reserve_mb.camoufox", "600"),
        ("tab", "t1"),
        ("tags", "{}"),
    ];
    assert_eq!(
        fields,
        expected.map(|(key, value)| (key.to_string(), value.to_string()))
    );
}

#[test]
fn a_version_names_its_row_and_keeps_its_channel() {
    let value = json!({"available": [{"version": "159.0", "source": "cft", "channel": "beta"}]});
    let Plan::List { group, .. } = plan(&value) else {
        panic!("expected a list");
    };
    let rendered = render_list(&[group], false);

    assert_eq!(
        rendered.split_whitespace().collect::<Vec<_>>(),
        ["available:", "159.0", "cft", "beta"]
    );
}

fn data_field(base64: bool) -> OutputFile {
    OutputFile {
        field: "data".to_string(),
        base64,
    }
}

#[test]
fn file_out() {
    let dir = tempfile::tempdir().expect("dir");
    let path = dir.path().join("b.html");
    let value = json!({"count": 1, "data": "<html>\n<p>"});

    let printed = file_output(&value, false, &data_field(false), Some(&path))
        .expect("written")
        .expect("printed");
    let Printed::Wrote {
        bytes, path: shown, ..
    } = printed
    else {
        panic!("expected a write");
    };

    assert_eq!(std::fs::read_to_string(&path).expect("read"), "<html>\n<p>");
    assert_eq!(bytes, 10);
    let whole = written(&value, "data", &shown, bytes);
    assert_eq!(whole["data"]["bytes"], 10);
    assert_eq!(whole["count"], 1);

    let Some(Printed::Text(text)) =
        file_output(&value, false, &data_field(false), None).expect("text")
    else {
        panic!("expected text");
    };
    assert_eq!(text, "<html>\n<p>");
}

#[test_case("text/markdown", Some(MARKDOWN) ; "text prints")]
#[test_case("application/json", Some(MARKDOWN) ; "json prints")]
#[test_case("image/png", None ; "binary needs a path")]
fn base64_output_without_a_path(mime: &str, expected: Option<&str>) {
    let value = json!({"mime": mime, "data": STANDARD.encode(MARKDOWN)});

    let printed = file_output(&value, false, &data_field(true), None);

    match (printed, expected) {
        (Ok(Some(Printed::Text(text))), Some(expected)) => assert_eq!(text, expected),
        (Err(error), None) => assert!(error.to_string().contains("pass -o")),
        _ => panic!("unexpected output for {mime}"),
    }
    assert!(matches!(
        file_output(&value, true, &data_field(true), None),
        Ok(None)
    ));
}
