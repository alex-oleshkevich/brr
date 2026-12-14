use std::fs;

use test_case::test_case;

use super::{BYTES_PER_KB, ELLIPSIS, MAX_LINE_CHARS, clean, tail};

const LINE: &str = "[1:2:ERROR:gpu_init.cc(1)] lost";

#[test_case("\u{1b}[31mred\u{1b}[0m", "red"; "csi colors")]
#[test_case("\u{1b}[2J\u{1b}[1;1Hcleared", "cleared"; "csi cursor")]
#[test_case("\u{1b}]0;title\u{7}after", "after"; "osc ended by bel")]
#[test_case("\u{1b}]8;;http://x\u{1b}\\link", "link"; "osc ended by st")]
#[test_case("a\u{1b}cb", "ab"; "two character escape")]
#[test_case("bell\u{7}\u{8}back\rret\tab", "bellbackret\tab"; "control characters")]
#[test_case("one\r\ntwo\n", "one\ntwo"; "line endings")]
fn clean_strips_control_sequences(text: &str, expected: &str) {
    assert_eq!(clean(text), expected);
}

#[test]
fn clean_caps_each_line() {
    let long = "x".repeat(MAX_LINE_CHARS + 5);

    let cleaned = clean(&format!("{long}\n{LINE}"));

    let (first, second) = cleaned.split_once('\n').unwrap();
    assert_eq!(first.chars().count(), MAX_LINE_CHARS + 1);
    assert!(first.ends_with(ELLIPSIS));
    assert_eq!(second, LINE);
}

#[tokio::test]
async fn tail_keeps_whole_lines_within_the_cap() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("browser.log");
    let lines: Vec<String> = (0..200).map(|n| format!("{LINE} {n}")).collect();
    let content = lines.join("\n") + "\n";
    fs::write(&path, &content).unwrap();

    let cut = tail(&path, 1).await.unwrap();

    assert!(cut.truncated);
    assert_eq!(cut.size_bytes, content.len() as u64);
    assert!(cut.text.0.len() as u64 <= BYTES_PER_KB);
    assert!(cut.text.0.ends_with(&lines[199]));
    assert!(lines.contains(&cut.text.0.lines().next().unwrap().to_owned()));
}

#[tokio::test]
async fn tail_of_a_small_file_is_all_of_it() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("browser.log");
    fs::write(&path, format!("{LINE}\n")).unwrap();

    let whole = tail(&path, 1).await.unwrap();

    assert!(!whole.truncated);
    assert_eq!(whole.text.0, LINE);
}
