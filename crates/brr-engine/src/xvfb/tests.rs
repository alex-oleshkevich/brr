use super::write_auth_file;

#[test]
fn the_auth_file_is_private_and_holds_a_fresh_cookie() {
    use std::os::unix::fs::PermissionsExt;

    let dir = tempfile::TempDir::new().unwrap();
    let first = dir.path().join("first");
    let second = dir.path().join("second");

    write_auth_file(&first).unwrap();
    write_auth_file(&second).unwrap();

    let mode = std::fs::metadata(&first).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let (a, b) = (
        std::fs::read(&first).unwrap(),
        std::fs::read(&second).unwrap(),
    );
    assert!(a.windows(18).any(|window| window == b"MIT-MAGIC-COOKIE-1"));
    assert_ne!(a, b);
}
