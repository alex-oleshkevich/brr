use std::path::PathBuf;

use brr_core::{
    Build, BuildChoice, BuildId, BuildSource, BuildState, Capability, Channel, Engine, Error,
    now_ms,
};
use brr_store::{Connection, Store, build};
use test_case::test_case;

use super::{resolve_build, validate_name};

const FIELD: &str = "name";

fn build_row(
    source: BuildSource,
    state: BuildState,
    channel: Option<&str>,
    installed_at: i64,
) -> Build {
    Build {
        id: BuildId::new(),
        source,
        engine: Engine::Chromium,
        name: "chrome".to_string(),
        version: format!("{}.{installed_at}", now_ms()),
        channel: channel.map(str::to_string),
        path: PathBuf::from("/nonexistent"),
        state,
        sha256: None,
        size_bytes: 0,
        capabilities: vec![Capability::Pdf],
        installed_at: Some(installed_at),
        last_referenced_at: None,
    }
}

fn channel(source: BuildSource, name: &str) -> BuildChoice {
    BuildChoice::Channel(Channel {
        source,
        name: name.to_string(),
    })
}

async fn with_builds(rows: Vec<Build>) -> Store {
    let store = Store::open_in_memory().unwrap();
    store
        .run(move |c| rows.iter().try_for_each(|b| build::insert(c, b)))
        .await
        .unwrap();

    store
}

async fn resolve(store: &Store, choice: BuildChoice) -> Result<Build, Error> {
    store
        .run(move |c: &mut Connection| resolve_build(c, &choice))
        .await
}

#[tokio::test]
async fn resolve_build_prefers_newest_cft_then_system() {
    let old = build_row(BuildSource::Cft, BuildState::Installed, Some("stable"), 1);
    let new = build_row(BuildSource::Cft, BuildState::Installed, Some("stable"), 2);
    let beta = build_row(BuildSource::Cft, BuildState::Installed, Some("beta"), 3);
    let system = build_row(BuildSource::System, BuildState::Registered, None, 4);
    let store = with_builds(vec![old, new.clone(), beta, system.clone()]).await;

    let stable = resolve(&store, channel(BuildSource::Cft, "stable"))
        .await
        .unwrap();
    let canary = resolve(&store, channel(BuildSource::Cft, "canary"))
        .await
        .unwrap();

    assert_eq!(stable.id, new.id);
    assert_eq!(canary.id, system.id);
}

#[test_case("."; "dot")]
#[test_case(".."; "dot dot")]
#[test_case("-rf"; "leading dash")]
#[test_case(""; "empty")]
#[test_case("a b"; "space")]
fn names_that_read_as_paths_or_flags_are_refused(name: &str) {
    assert!(matches!(
        validate_name(name, FIELD),
        Err(Error::InvalidArgument { field, .. }) if field == FIELD
    ));
}
