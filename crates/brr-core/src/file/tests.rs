use super::{FileOut, TextUpload, Upload};

#[test]
fn debug_hides_content() {
    assert_eq!(format!("{:?}", Upload(vec![0, 1, 2])), "Upload(3 bytes)");
    assert_eq!(
        format!("{:?}", FileOut(vec![9; 5].into())),
        "FileOut(5 bytes)"
    );

    let text = format!("{:?}", TextUpload("hunter2".to_string()));

    assert_eq!(text, "TextUpload(7 bytes)");
    assert!(!text.contains("hunter2"));
}
