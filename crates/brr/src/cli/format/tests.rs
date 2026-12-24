use super::{Group, MAX_CELL_CHARS, render_list, sanitize};

#[test]
fn control_characters_are_stripped_and_cells_capped() {
    let hostile = format!("\x1b[31mred\n{}", "x".repeat(MAX_CELL_CHARS * 2));
    let groups = [Group::new("tabs").entry("name", &[hostile])];
    let text = render_list(&groups, false);

    assert!(!text.contains('\x1b'));
    assert!(text.contains("[31mred"));
    assert_eq!(text.lines().count(), 2);
    assert!(text.trim_end().ends_with('…'));
}

#[test]
fn multi_line_text_keeps_newlines_and_tabs_but_not_escapes() {
    let text = "a\tb\r\n\x1b[31mc\n";

    assert_eq!(sanitize(text, usize::MAX, true), "a\tb\n[31mc\n");
    assert_eq!(sanitize(text, usize::MAX, false), "ab[31mc");
}
