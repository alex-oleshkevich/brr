use std::fs;

use brr_core::Error;
use serde_json::{Value, json};
use tempfile::TempDir;

use super::{CHUNK_CODE_POINTS, chunk_env, validate_config};

const TOTAL_CODE_POINTS: usize = 70_000;
const EMOJI: char = '\u{1F600}';
const MANY_CHUNKS: usize = 10;

fn code_points(chunk: &str) -> usize {
    chunk.chars().count()
}

#[test]
fn chunking_never_splits_a_character() {
    // The emoji is the last code point of the first chunk, and four bytes long
    let mut text = "a".repeat(CHUNK_CODE_POINTS - 1);
    text.push(EMOJI);
    text.push_str(&"b".repeat(TOTAL_CODE_POINTS - CHUNK_CODE_POINTS));
    assert_eq!(code_points(&text), TOTAL_CODE_POINTS);

    let chunks = chunk_env("CAMOU_CONFIG", &text);

    assert_eq!(chunks.len(), 3);
    assert!(
        chunks
            .iter()
            .all(|(_, chunk)| code_points(chunk) <= CHUNK_CODE_POINTS)
    );
    assert!(chunks[0].1.ends_with(EMOJI));
    let joined: String = chunks.iter().map(|(_, chunk)| chunk.as_str()).collect();
    assert_eq!(joined, text);
}

#[test]
fn chunking_numbers_the_chunks_for_the_browser_to_join_in_order() {
    let text = "x".repeat(CHUNK_CODE_POINTS * MANY_CHUNKS);

    let chunks = chunk_env("CAMOU_PREFS", &text);

    let names: Vec<&str> = chunks.iter().map(|(name, _)| name.as_str()).collect();
    assert_eq!(names.len(), MANY_CHUNKS);
    assert_eq!(names[0], "CAMOU_PREFS_1");
    assert_eq!(names[MANY_CHUNKS - 1], "CAMOU_PREFS_10");
}

#[test]
fn config_is_checked_against_the_builds_properties() {
    let build = TempDir::new().unwrap();
    fs::write(
        build.path().join("properties.json"),
        r#"[{"property": "navigator.buildID", "type": "str"}, {"property": "old.key", "type": "str", "removed": "150"}]"#,
    )
    .unwrap();
    let check = |config: Value| validate_config(config.as_object().unwrap(), build.path());

    assert!(check(json!({"navigator.buildID": "1", "old.key": 7, "not.in.this.build": 7})).is_ok());
    assert!(matches!(
        check(json!({"navigator.buildID": 5})),
        Err(Error::InvalidArgument { field, .. }) if field == "fingerprint"
    ));
}
