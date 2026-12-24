use std::{fs, path::PathBuf};

use brr_core::{Build, BuildId, BuildSource, BuildState, ConflictReason, Engine, Error};
use test_case::test_case;

use super::{ensure_no_downgrade, restore::restorable_urls};

const LAST_VERSION: &str = "131.0.6778.85\n";

fn build_row(source: BuildSource, version: &str) -> Build {
    Build {
        id: BuildId::new(),
        source,
        engine: Engine::Chromium,
        name: "chrome".to_string(),
        version: version.to_string(),
        channel: None,
        path: PathBuf::from("/nonexistent"),
        state: BuildState::Installed,
        sha256: None,
        size_bytes: 0,
        capabilities: Vec::new(),
        installed_at: None,
        last_referenced_at: None,
    }
}

#[test_case("130.0.6723.58", true; "older browser is refused")]
#[test_case("131.0.6778.85", false; "same version passes")]
#[test_case("132.0.0.1", false; "newer browser passes")]
fn downgrade_check(build_version: &str, refused: bool) {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("Last Version"), LAST_VERSION).unwrap();

    let result = ensure_no_downgrade(dir.path(), &build_row(BuildSource::Cft, build_version));

    if refused {
        assert_eq!(
            result,
            Err(Error::Conflict {
                reason: ConflictReason::Downgrade,
                detail: None
            })
        );
    } else {
        assert_eq!(result, Ok(()));
    }
}

#[test_case(&["https://a.test/", "about:blank", "chrome://newtab/", "data:text/html,x", "devtools://devtools/x", "https://b.test/"], &["https://a.test/", "https://b.test/"]; "internal pages are skipped")]
#[test_case(&[], &[]; "no tabs")]
fn restorable_urls_keeps_pages_in_order(urls: &[&str], expected: &[&str]) {
    assert_eq!(restorable_urls(urls.iter().copied()), expected);
}
