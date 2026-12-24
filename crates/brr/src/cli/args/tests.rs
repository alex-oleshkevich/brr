use brr_core::{Http, Method, OperationSpec, Toolset};
use clap::Command;
use schemars::{Schema, SchemaGenerator, json_schema};
use serde_json::{Value, json};
use test_case::test_case;

use crate::cli::{
    args::{add, input},
    command, leaf_op,
};

const TAB_ID: &str = "01JABCDEFGHJKMNPQRSTVWXYZ0";

fn parse(argv: &[&str]) -> Value {
    let matches = command().get_matches_from(argv);
    let (op, leaf) = leaf_op(&matches).expect("an op command");

    input(op.spec, leaf).expect("input")
}

#[test]
fn navigate_flags_and_positional_become_input() {
    let input = parse(&[
        "brr",
        "tab",
        "navigate",
        "https://x",
        "--tab-id",
        TAB_ID,
        "--wait-until",
        "domcontentloaded",
    ]);

    assert_eq!(
        input,
        json!({"url": "https://x", "tab_id": TAB_ID, "wait_until": "domcontentloaded"})
    );
}

#[test]
fn enum_lists_split_on_commas() {
    let input = parse(&[
        "brr",
        "tab",
        "block-requests",
        "--types",
        "image,font",
        "--types",
        "media",
        "--tab-id",
        TAB_ID,
    ]);

    assert_eq!(
        input,
        json!({"types": ["image", "font", "media"], "tab_id": TAB_ID})
    );
}

#[test_case("screenshot", "--full-page", true ; "image flag on an image")]
#[test_case("markdown", "--full-page", false ; "image flag on text")]
#[test_case("pdf", "--paper=A4", true ; "pdf flag on a pdf")]
#[test_case("screenshot", "--paper=A4", false ; "pdf flag on an image")]
fn shot_takes_only_the_flags_of_its_kind(kind: &str, flag: &str, taken: bool) {
    let argv = ["brr", "shot", kind, "https://x", flag];

    assert_eq!(command().try_get_matches_from(argv).is_ok(), taken);
}

#[test]
fn settings_set_takes_key_value_pairs_with_json_values() {
    let input = parse(&[
        "brr",
        "settings",
        "set",
        "ui.theme",
        "dark",
        "limits.max",
        "3",
    ]);

    assert_eq!(input, json!({"ui.theme": "dark", "limits.max": 3}));
}

fn import_input(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "type": "object",
        "properties": {
            "profile": {"type": "string"},
            "data": {"type": "string", "x-brr-file": "in"},
            "format": {"type": "string", "enum": ["netscape", "json"]}
        },
        "required": ["profile", "data"]
    })
}

fn export_output(_: &mut SchemaGenerator) -> Schema {
    json_schema!({
        "type": "object",
        "properties": {
            "count": {"type": "integer"},
            "data": {"type": "string", "x-brr-file": "out", "contentEncoding": "base64"}
        }
    })
}

static COOKIES_IMPORT: OperationSpec = OperationSpec {
    name: "test.import",
    group: "test",
    toolset: Toolset::System,
    summary: "test",
    http: Http {
        method: Method::Post,
        path: "/test",
    },
    cli: &["import"],
    cli_positional: &["profile"],
    mcp_tool: None,
    read_only: false,
    capability: None,
    input_schema: import_input,
    output_schema: export_output,
};

#[test]
fn file_in_text() {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("cookies.txt");
    std::fs::write(&file, "a\tb").expect("write");

    let command = add(Command::new("import"), &COOKIES_IMPORT);
    let matches = command.get_matches_from([
        "import",
        "work",
        "-i",
        file.to_str().expect("utf-8"),
        "--format",
        "netscape",
    ]);

    assert_eq!(
        input(&COOKIES_IMPORT, &matches).expect("input"),
        json!({"profile": "work", "data": "a\tb", "format": "netscape"})
    );
}

#[test]
fn clear_sends_null_for_a_nullable_field() {
    let input = parse(&[
        "brr",
        "profile",
        "update",
        "work",
        "--clear-disk-quota-bytes",
    ]);

    assert_eq!(input, json!({"profile": "work", "disk_quota_bytes": null}));
}

#[test]
fn upload_file_reads_local_paths_into_items() {
    let dir = tempfile::tempdir().expect("dir");
    let file = dir.path().join("note.txt");
    std::fs::write(&file, "hi").expect("write");
    let path = file.to_str().expect("utf-8");

    let input = parse(&[
        "brr",
        "tab",
        "upload-file",
        "--selector",
        "input",
        "--files",
        path,
        "--tab-id",
        TAB_ID,
    ]);

    assert_eq!(
        input,
        json!({
            "selector": "input",
            "files": [{"name": "note.txt", "data": "aGk="}],
            "tab_id": TAB_ID
        })
    );
}
