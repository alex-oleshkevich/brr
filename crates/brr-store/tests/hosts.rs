use brr_core::{
    AdmissionMode, Display, Error, Host, HostId, HostStatus, Instance, InstanceId, InstanceKind,
    InstanceState,
};
use brr_store::{Store, host, instance};

const NOW: i64 = 1_700_000_000_000;
const NAME: &str = "box-1";
const DOCKER_URL: &str = "ssh://alex@box.example.com";
const MAX_INSTANCES: u32 = 4;

fn host_named(name: &str) -> Host {
    Host {
        id: HostId::new(),
        name: name.to_string(),
        docker_url: DOCKER_URL.to_string(),
        max_instances: MAX_INSTANCES,
        enabled: true,
        created_at: NOW,
        status: HostStatus::default(),
    }
}

fn instance_on(host_id: HostId, state: InstanceState) -> Instance {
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
        host_id: Some(host_id),
        build: None,
        tab_count: 0,
        lease_count: 0,
        rss_bytes: None,
        capabilities: Vec::new(),
    }
}

#[tokio::test]
async fn deleting_a_host_clears_its_runs() -> Result<(), Error> {
    let store = Store::open_in_memory()?;
    let saved = host_named(NAME);
    let host_id = saved.id;
    let run = instance_on(host_id, InstanceState::Stopped);
    let instance_id = run.id;

    let loaded = store
        .run(move |c| {
            host::insert(c, &saved)?;
            instance::insert(c, &run)?;
            host::delete(c, &host_id)?;
            instance::get(c, &instance_id)
        })
        .await?;

    assert_eq!(loaded.host_id, None);

    Ok(())
}
