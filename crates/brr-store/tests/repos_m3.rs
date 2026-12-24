use std::path::PathBuf;

use brr_core::{
    AdmissionMode, Build, BuildChoice, BuildId, BuildSource, BuildState, Channel, Display, Engine,
    Error, ExtensionId, Instance, InstanceId, InstanceKind, InstanceState, PoolId, Profile,
    ProfileId, ProfileKind, ProfileSettings, ProxyChoice, ProxyId,
};
use brr_store::{Connection, Store, build, extension, instance, profile};
use tempfile::TempDir;

const NOW: i64 = 1_700_000_000_000;

#[allow(clippy::unwrap_used)]
fn open() -> (TempDir, Store) {
    let dir = TempDir::new().unwrap();
    let store = Store::open(&dir.path().join("brr.db")).unwrap();

    (dir, store)
}

fn profile_named(name: &str, settings: ProfileSettings) -> Profile {
    Profile {
        id: ProfileId::new(),
        name: name.to_string(),
        kind: ProfileKind::Persistent,
        template_id: None,
        template_name: None,
        settings,
        pinned: false,
        notes: String::new(),
        tags: Vec::new(),
        data_dir: None,
        disk_quota_bytes: None,
        backup_schedule: None,
        backup_keep: 7,
        created_at: NOW,
        updated_at: NOW,
        capabilities: Vec::new(),
        login_status: None,
        builtin: false,
    }
}

fn build_named(version: &str) -> Build {
    Build {
        id: BuildId::new(),
        source: BuildSource::Cft,
        engine: Engine::Chromium,
        name: "Chrome for Testing".to_string(),
        version: version.to_string(),
        channel: None,
        path: PathBuf::from(format!("/builds/{version}/chrome")),
        state: BuildState::Installed,
        sha256: None,
        size_bytes: 1,
        capabilities: Vec::new(),
        installed_at: Some(NOW),
        last_referenced_at: None,
    }
}

#[test]
#[allow(clippy::unwrap_used)]
fn migrates_0002() {
    let dir = TempDir::new().unwrap();
    let db_file = dir.path().join("brr.db");
    let extension_id = ExtensionId::new();

    {
        let c = Connection::open(&db_file).unwrap();
        c.execute_batch(include_str!("../src/migrations/0001_init.sql"))
            .unwrap();
        c.pragma_update(None, "user_version", 1).unwrap();
        c.execute(
            "INSERT INTO extension (id, engine, source, source_ref, name) VALUES (?1, 'chromium', 'cws', 'abc', 'abc')",
            [extension_id.to_string()],
        )
        .unwrap();
        c.execute(
            "INSERT INTO extension_version (extension_id, version, path, fetched_at) VALUES (?1, '1.0.0', '/e', 5)",
            [extension_id.to_string()],
        )
        .unwrap();
    }

    for _ in 0..2 {
        let store = Store::open(&db_file).unwrap();
        let loaded = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap()
            .block_on(store.run(move |c| extension::get(c, &extension_id)))
            .unwrap();

        assert_eq!(loaded.versions.len(), 1);
        assert_eq!(loaded.versions[0].size_bytes, 0);
        assert_eq!(loaded.versions[0].fetched_at, 5);
        assert_eq!(loaded.versions[0].last_referenced_at, None);
    }
}

#[tokio::test]
async fn references() {
    let (_dir, store) = open();

    store
        .run(|c| {
            let (proxy_id, pool_id) = (ProxyId::new(), PoolId::new());
            let pinned = build_named("1.0.0");
            build::insert(c, &pinned)?;

            let channel = |name: &str| Channel {
                source: BuildSource::Cft,
                name: name.to_string(),
            };
            let with = |build: BuildChoice, proxy: Option<ProxyChoice>| ProfileSettings {
                build,
                proxy,
                ..ProfileSettings::default()
            };

            let via_proxy = profile_named(
                "via-proxy",
                with(
                    BuildChoice::BuildId(pinned.id),
                    Some(ProxyChoice::ProxyId(proxy_id)),
                ),
            );
            let via_pool = profile_named(
                "via-pool",
                with(
                    BuildChoice::Channel(channel("stable")),
                    Some(ProxyChoice::PoolId(pool_id)),
                ),
            );
            let plain = profile_named("plain", with(BuildChoice::Channel(channel("stable")), None));
            let beta = profile_named("beta", with(BuildChoice::Channel(channel("beta")), None));
            for p in [&via_proxy, &via_pool, &plain, &beta] {
                profile::insert(c, p)?;
            }

            assert_eq!(
                profile::using_proxy(c, &proxy_id)?,
                vec![(via_proxy.id, "via-proxy".to_string())]
            );
            assert_eq!(
                profile::using_pool(c, &pool_id)?,
                vec![(via_pool.id, "via-pool".to_string())]
            );
            assert_eq!(
                profile::pinning_build(c, &pinned.id)?,
                vec![(via_proxy.id, "via-proxy".to_string())]
            );
            assert_eq!(
                profile::followed_channels(c)?,
                vec![channel("beta"), channel("stable")]
            );

            c.execute(
                "UPDATE profile SET channel = 'garbage' WHERE id = ?1",
                [beta.id.to_string()],
            )
            .map_err(|e| Error::Internal {
                message: e.to_string(),
            })?;
            assert_eq!(profile::followed_channels(c)?, vec![channel("stable")]);

            Ok(())
        })
        .await
        .unwrap();
}

#[tokio::test]
async fn build_references() {
    let (_dir, store) = open();

    store
        .run(|c| {
            let used = build_named("1.0.0");
            let idle = build_named("2.0.0");
            build::insert(c, &used)?;
            build::insert(c, &idle)?;

            let running = Instance {
                build_id: Some(used.id),
                ..instance_in(InstanceState::Running)
            };
            let stopped = Instance {
                build_id: Some(idle.id),
                ..instance_in(InstanceState::Stopped)
            };
            instance::insert(c, &running)?;
            instance::insert(c, &stopped)?;

            assert_eq!(instance::using_build(c, &used.id)?, vec![running.id]);
            assert!(instance::using_build(c, &idle.id)?.is_empty());

            build::touch_referenced(c, &[used.id], NOW)?;
            assert_eq!(build::get(c, &used.id)?.last_referenced_at, Some(NOW));
            assert_eq!(build::get(c, &idle.id)?.last_referenced_at, None);

            build::delete(c, &idle.id)?;
            assert!(matches!(
                build::get(c, &idle.id),
                Err(Error::NotFound { .. })
            ));

            Ok(())
        })
        .await
        .unwrap();
}

fn instance_in(state: InstanceState) -> Instance {
    Instance {
        id: InstanceId::new(),
        kind: InstanceKind::Managed,
        profile_id: None,
        build_id: None,
        state,
        display: Display::Headless,
        priority: 5,
        admission: AdmissionMode::Queue,
        pid: None,
        log_path: None,
        cdp_url: None,
        data_dir: None,
        ephemeral: false,
        promote_to_name: None,
        restart_count: 0,
        last_activity_at: NOW,
        queued_at: NOW,
        started_at: None,
        ended_at: None,
        end_reason: None,
        error: None,
        profile_name: None,
        settings: None,
        template_id: None,
        template_name: None,
        extensions: None,
        proxy_id: None,
        sandbox: None,
        traffic: None,
        host_id: None,
        build: None,
        tab_count: 0,
        lease_count: 0,
        rss_bytes: None,
        capabilities: Vec::new(),
    }
}
