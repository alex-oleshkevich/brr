use std::path::Path;

use brr_core::{Error, Secret, model::BackendKind, settings::StorageSettings};

use crate::{Backend, Config, S3Config, config};

fn r2_settings() -> StorageSettings {
    StorageSettings {
        backend: BackendKind::R2,
        bucket: Some("b".into()),
        access_key_id: Some("k".into()),
        r2_account_id: Some("abc123".into()),
        ..StorageSettings::default()
    }
}

fn s3_config(result: Result<Config, Error>) -> S3Config {
    match result.unwrap() {
        Config::S3(config) => config,
        Config::Local { .. } => panic!("expected an S3 config"),
    }
}

#[test]
fn debug_hides_the_secret() {
    let settings = r2_settings();
    let config = s3_config(config(
        &settings,
        Some(Secret::new("hunter2hunter2")),
        Path::new("/"),
    ));

    assert!(!format!("{config:?}").contains("hunter2"));
}

#[test]
fn holds_follows_endpoint_and_bucket() {
    let secret = || Some(Secret::new("s"));
    let settings = |endpoint: &str, bucket: &str| StorageSettings {
        backend: BackendKind::S3,
        endpoint: Some(endpoint.into()),
        bucket: Some(bucket.into()),
        access_key_id: Some("k".into()),
        ..StorageSettings::default()
    };
    let open = |settings: &StorageSettings| {
        Backend::open(config(settings, secret(), Path::new("/data")).unwrap()).unwrap()
    };

    let base = open(&settings("http://a.example:9000", "one"));
    let same = open(&settings("http://a.example:9000/", "one"));
    let other_bucket = open(&settings("http://a.example:9000", "two"));
    let other_endpoint = open(&settings("http://b.example:9000", "one"));

    let location = format!("{}artifacts/a/f.png", base.key_prefix());

    assert_eq!(base.key_prefix(), same.key_prefix());
    assert!(base.holds("s3", &location));
    assert!(same.holds("s3", &location));
    assert!(!other_bucket.holds("s3", &location));
    assert!(!other_endpoint.holds("s3", &location));
    assert!(!base.holds("r2", &location));
}
