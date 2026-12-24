use std::{collections::BTreeMap, fs, path::PathBuf};

use serde_json::json;
use tempfile::TempDir;
use test_case::test_case;

use super::{Source, load, patch};
use crate::{Error, Settings, Theme};

const CONFIG_FILE: &str = "config.toml";
const COMMENT: &str = "# my favourite theme";
const THEMED_CONFIG: &str = "# my favourite theme\n[ui]\ntheme = \"light\"\n";

fn env(vars: &[(&str, &str)]) -> Vec<(String, String)> {
    vars.iter()
        .map(|(name, value)| (name.to_string(), value.to_string()))
        .collect()
}

fn config_in(dir: &TempDir, text: &str) -> PathBuf {
    let path = dir.path().join(CONFIG_FILE);
    fs::write(&path, text).unwrap();

    path
}

fn changes(leaf: &str, value: serde_json::Value) -> BTreeMap<String, serde_json::Value> {
    BTreeMap::from([(leaf.to_string(), value)])
}

#[test]
fn load_without_file_applies_env_over_defaults() {
    let dir = TempDir::new().unwrap();

    let (settings, sources) = load(
        &dir.path().join(CONFIG_FILE),
        &env(&[("BRR_LIMITS__MAX_INSTANCES", "4")]),
    )
    .unwrap();

    assert_eq!(settings.limits.max_instances, 4);
    assert_eq!(sources["limits.max_instances"], Source::Env);
    assert_eq!(sources["idle.tab_min"], Source::Default);
    assert_eq!(sources["server.socket"], Source::Default);
}

#[test]
fn load_marks_file_keys_and_env_wins_over_file() {
    let dir = TempDir::new().unwrap();
    let path = config_in(&dir, "[ui]\ntheme = \"light\"\n[idle]\ntab_min = 2\n");

    let (settings, sources) = load(&path, &env(&[("BRR_IDLE__TAB_MIN", "3")])).unwrap();

    assert_eq!(settings.ui.theme, Theme::Light);
    assert_eq!(settings.idle.tab_min, 3);
    assert_eq!(sources["ui.theme"], Source::File);
    assert_eq!(sources["idle.tab_min"], Source::Env);
}

#[test]
fn load_rejects_unknown_file_keys() {
    let dir = TempDir::new().unwrap();
    let path = config_in(&dir, "[ui]\nthemee = \"dark\"\n");

    assert!(matches!(
        load(&path, &[]).unwrap_err(),
        Error::InvalidArgument { .. }
    ));
}

#[test]
fn patch_sets_value_and_keeps_comments() {
    let dir = TempDir::new().unwrap();
    let path = config_in(&dir, THEMED_CONFIG);

    patch(&path, &changes("ui.theme", json!("dark"))).unwrap();

    let (settings, _) = load(&path, &[]).unwrap();
    assert_eq!(settings.ui.theme, Theme::Dark);
    assert!(fs::read_to_string(&path).unwrap().starts_with(COMMENT));
}

#[test]
fn patch_with_null_removes_the_key() {
    let dir = TempDir::new().unwrap();
    let path = config_in(&dir, THEMED_CONFIG);

    patch(&path, &changes("ui.theme", json!(null))).unwrap();

    let (settings, sources) = load(&path, &[]).unwrap();
    assert_eq!(settings.ui.theme, Theme::System);
    assert_eq!(sources["ui.theme"], Source::Default);
}

#[test]
fn patch_rejects_bad_changes_and_leaves_the_file_unchanged() {
    let dir = TempDir::new().unwrap();
    let path = config_in(&dir, THEMED_CONFIG);

    for (leaf, value) in [
        ("ui.theme", json!(3)),
        ("ui.themee", json!("dark")),
        ("nope.key", json!(1)),
        ("theme", json!("dark")),
    ] {
        let error = patch(&path, &changes(leaf, value)).unwrap_err();

        assert!(matches!(error, Error::InvalidArgument { ref field, .. } if field == leaf));
        assert_eq!(fs::read_to_string(&path).unwrap(), THEMED_CONFIG);
    }
}

const ZERO_MINIMUMS: [(&str, &str); 6] = [
    ("limits", "max_instances"),
    ("limits", "max_tabs_per_instance"),
    ("idle", "tab_min"),
    ("idle", "instance_min"),
    ("retention", "download_max_mb"),
    ("limits.max_instances_per_engine", "camoufox"),
];

#[test]
fn load_and_patch_reject_zero_minimums() {
    for (section, key) in ZERO_MINIMUMS {
        let dir = TempDir::new().unwrap();
        let leaf = format!("{section}.{key}");

        let from_file = load(&config_in(&dir, &format!("[{section}]\n{key} = 0\n")), &[]);
        assert!(
            matches!(from_file, Err(Error::InvalidArgument { ref field, .. }) if field.ends_with(key)),
            "{leaf}: {from_file:?}"
        );

        let env_name = format!(
            "BRR_{}__{}",
            section.replace('.', "_").to_uppercase(),
            key.to_uppercase()
        );
        if !section.contains('.') {
            let from_env = load(&dir.path().join("none.toml"), &env(&[(&env_name, "0")]));
            assert!(
                matches!(from_env, Err(Error::InvalidArgument { .. })),
                "{leaf}"
            );
        }

        let path = config_in(&dir, THEMED_CONFIG);
        let patched = patch(&path, &changes(&leaf, json!(0)));
        assert!(
            matches!(patched, Err(Error::InvalidArgument { .. })),
            "{leaf}"
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), THEMED_CONFIG);
    }
}

#[test_case(|s| s.bitwarden.server_url = "http://vault.example.com".to_string(), "bitwarden.server_url"; "plain http")]
#[test_case(|s| s.bitwarden.server_url = "http://localhost.evil.com".to_string(), "bitwarden.server_url"; "localhost lookalike")]
#[test_case(|s| s.bitwarden.server_url = "https://".to_string(), "bitwarden.server_url"; "empty host")]
#[test_case(|s| s.bitwarden.server_url = "vault.example.com".to_string(), "bitwarden.server_url"; "no scheme")]
fn validate_rejects_bad_bitwarden_values(change: fn(&mut Settings), expected_field: &str) {
    let mut settings = Settings::default();
    settings.validate().unwrap();
    change(&mut settings);

    let error = settings.validate().unwrap_err();

    let Error::InvalidArgument { field, .. } = error else {
        panic!("expected InvalidArgument, got {error:?}");
    };
    assert_eq!(field, expected_field);
}

#[test]
fn patch_keeps_a_private_config_private() {
    use std::os::unix::fs::PermissionsExt;

    let dir = TempDir::new().unwrap();
    let path = config_in(&dir, THEMED_CONFIG);
    fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();

    patch(&path, &changes("ui.theme", json!("dark"))).unwrap();

    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o600
    );
}
