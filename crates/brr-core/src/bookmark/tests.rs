use super::{Bookmark, MAX_DEPTH, count, from_html, to_html};
use crate::Error;

fn link(title: &str, url: &str, add_date: Option<i64>) -> Bookmark {
    Bookmark {
        title: title.to_string(),
        url: Some(url.to_string()),
        add_date,
        children: Vec::new(),
    }
}

fn folder(title: &str, children: Vec<Bookmark>) -> Bookmark {
    Bookmark {
        title: title.to_string(),
        url: None,
        add_date: Some(1_700_000_000),
        children,
    }
}

fn nested(depth: usize) -> String {
    let mut html = String::from("<DL><p>\n");

    for level in 0..depth {
        html.push_str(&format!("<DT><H3>f{level}</H3>\n<DL><p>\n"));
    }

    html + &"</DL><p>\n".repeat(depth + 1)
}

#[test]
fn round_trips_folder_and_top_level_link() {
    let tree = vec![
        folder(
            "Work & <Play>",
            vec![
                link(
                    "Rust \"lang\"",
                    "https://rust-lang.org/?a=1&b=2",
                    Some(1_600_000_000),
                ),
                link("it's", "https://example.com/", None),
            ],
        ),
        link("Top", "https://top.example/", Some(5)),
    ];
    let html = to_html(&tree);
    let parsed = from_html(&html).unwrap();

    assert!(html.starts_with("<!DOCTYPE NETSCAPE-Bookmark-file-1>"));
    assert_eq!(parsed, tree);
    assert_eq!(count(&parsed), 3);
    assert_eq!(from_html(&to_html(&parsed)).unwrap(), tree);
}

#[test]
fn depth_limit_accepts_the_maximum_and_rejects_one_more() {
    assert_eq!(count(&from_html(&nested(MAX_DEPTH)).unwrap()), 0);
    assert!(matches!(
        from_html(&nested(MAX_DEPTH + 1)),
        Err(Error::InvalidArgument { field, .. }) if field == "data"
    ));
}
