use std::{fs, os::unix::fs::PermissionsExt, path::Path};

use super::detect_system;

const SCRIPT_VERSION: &str = "152.0.1.2";

fn write_script(path: &Path, body: &str) {
    fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(path, fs::Permissions::from_mode(0o755)).unwrap();
}

#[tokio::test]
async fn detect_dedupes_symlinks() {
    let dir = tempfile::tempdir().unwrap();
    let target = dir.path().join("chromium");
    write_script(&target, &format!("echo 'Chromium {SCRIPT_VERSION}'"));
    std::os::unix::fs::symlink(&target, dir.path().join("chromium-browser")).unwrap();
    let canonical = target.canonicalize().unwrap();

    // Chrome's vendor install at /opt may exist on the host and hides the google-chrome wrappers.
    let detected = detect_system(dir.path().as_os_str()).await;
    let ours: Vec<_> = detected
        .iter()
        .filter(|d| d.path.starts_with(dir.path().canonicalize().unwrap()))
        .collect();

    assert_eq!(ours.len(), 1);
    assert_eq!(ours[0].name, "Chromium");
    assert_eq!(ours[0].version, SCRIPT_VERSION);
    assert_eq!(ours[0].path, canonical);
}
