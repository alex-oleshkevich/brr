#![allow(clippy::unwrap_used)]

use crate::common;

use std::{sync::Arc, time::Duration};

use brr_core::{
    ClientId, ClientKind, Empty, Error, Http, InstanceId, Method, OperationSpec, TabId, Toolset,
    schema,
};
use brr_daemon::{
    App, CallClient, Ctx,
    ops::{self, OpRegistration},
    services::leases::{expect_take_over, run_watched},
};
use futures::{FutureExt, future::BoxFuture};
use serde_json::{Value, json};
use test_case::test_case;
use tokio::time;

use common::{ctx, scratch_app, settled};

const SETTLE: Duration = Duration::from_secs(5);
const STAYS_RUNNING: Duration = Duration::from_millis(200);

static PANICKING: OperationSpec = OperationSpec {
    name: "test.panic",
    group: "test",
    toolset: Toolset::System,
    summary: "panics",
    http: Http {
        method: Method::Get,
        path: "/v1/test/panic",
    },
    cli: &["test", "panic"],
    cli_positional: &[],
    mcp_tool: None,
    read_only: true,
    capability: None,
    input_schema: schema::<Empty>,
    output_schema: schema::<Empty>,
};

static PANICKING_OP: OpRegistration = OpRegistration {
    spec: &PANICKING,
    handler: panic_handler,
};

fn panic_handler(_ctx: Ctx, _input: Value) -> BoxFuture<'static, Result<Value, Error>> {
    async { panic!("a dependency panicked") }.boxed()
}

async fn call(app: &Arc<App>, name: &str, input: Value) -> Result<Value, Error> {
    ops::dispatch(ctx(app), ops::find(name).unwrap(), input).await
}

fn call_client(kind: ClientKind) -> CallClient {
    CallClient {
        client_id: ClientId::new(),
        kind,
        label: "test".to_string(),
        implicit: true,
    }
}

#[tokio::test]
async fn a_panicking_op_answers_internal() {
    let (_dir, app) = scratch_app().await;

    let result = ops::dispatch(ctx(&app), &PANICKING_OP, json!({})).await;

    assert!(matches!(result, Err(Error::Internal { .. })), "{result:?}");
}

#[tokio::test]
async fn stop_waits_for_other_clients_leases_except_for_the_ui() {
    let (_dir, app) = scratch_app().await;
    let (owner, other, ui) = (
        call_client(ClientKind::Mcp),
        call_client(ClientKind::Cli),
        call_client(ClientKind::Ui),
    );
    let instance_id = InstanceId::new();
    app.leases
        .acquire_tab(&app, &owner, &instance_id, &TabId::new())
        .await
        .unwrap();

    let refused = app.leases.guard_stop(&other, &instance_id).await;
    assert_eq!(
        refused,
        Err(Error::LeaseHeld {
            client_id: owner.client_id.clone()
        })
    );
    app.leases.guard_stop(&owner, &instance_id).await.unwrap();
    app.leases.guard_stop(&ui, &instance_id).await.unwrap();
    app.leases
        .guard_stop(&other, &InstanceId::new())
        .await
        .unwrap();
}

enum Taken {
    Release,
    TakeOver,
    ClientEnd,
}

// A call that holds a Tab Lease and then hangs, like a slow page operation.
fn hanging_call(
    app: &Arc<App>,
    client: &CallClient,
    instance_id: InstanceId,
    tab_id: TabId,
    waits_for_person: bool,
) -> tokio::task::JoinHandle<Result<(), Error>> {
    let (app, client) = (Arc::clone(app), client.clone());

    tokio::spawn(run_watched(async move {
        app.leases
            .guard(&app, &client, &instance_id, Some(&tab_id), false)
            .await?;
        if waits_for_person {
            expect_take_over();
        }

        std::future::pending().await
    }))
}

#[test_case(Taken::Release; "released")]
#[test_case(Taken::TakeOver; "taken over")]
#[test_case(Taken::ClientEnd; "client ended")]
#[tokio::test]
async fn a_call_whose_lease_is_taken_away_ends_with_lease_lost(taken: Taken) {
    let (_dir, app) = scratch_app().await;
    let (agent, human) = (call_client(ClientKind::Mcp), call_client(ClientKind::Ui));
    let (instance_id, tab_id) = (InstanceId::new(), TabId::new());
    let running = hanging_call(&app, &agent, instance_id, tab_id, false);
    settled(async || app.leases.tab_lease(&tab_id).await.is_some()).await;
    let lease_id = app.leases.tab_lease(&tab_id).await.unwrap().lease_id;

    match taken {
        Taken::Release => {
            app.leases.release(&app, &agent, &lease_id).await.unwrap();
        }
        Taken::TakeOver => {
            app.leases
                .take_over(&app, &human, &instance_id, &tab_id)
                .await
                .unwrap();
        }
        Taken::ClientEnd => app
            .leases
            .release_client(&app, &agent.client_id, brr_core::ReleaseReason::ClientEnded)
            .await
            .unwrap(),
    }

    let result = time::timeout(SETTLE, running).await.unwrap().unwrap();
    assert_eq!(result, Err(Error::LeaseLost));
}

#[tokio::test]
async fn a_closed_tab_does_not_make_its_call_lose_the_lease() {
    let (_dir, app) = scratch_app().await;
    let agent = call_client(ClientKind::Mcp);
    let (instance_id, tab_id) = (InstanceId::new(), TabId::new());
    let running = hanging_call(&app, &agent, instance_id, tab_id, false);
    settled(async || app.leases.tab_lease(&tab_id).await.is_some()).await;

    app.leases
        .release_tab(&app, &tab_id, brr_core::ReleaseReason::TabClosed)
        .await
        .unwrap();

    assert!(
        time::timeout(STAYS_RUNNING, running).await.is_err(),
        "the call must keep running"
    );
}

#[tokio::test]
async fn a_call_waiting_for_a_person_survives_the_take_over() {
    let (_dir, app) = scratch_app().await;
    let (agent, human) = (call_client(ClientKind::Mcp), call_client(ClientKind::Ui));
    let (instance_id, tab_id) = (InstanceId::new(), TabId::new());
    let running = hanging_call(&app, &agent, instance_id, tab_id, true);
    settled(async || app.leases.tab_lease(&tab_id).await.is_some()).await;

    app.leases
        .take_over(&app, &human, &instance_id, &tab_id)
        .await
        .unwrap();

    assert!(
        time::timeout(STAYS_RUNNING, running).await.is_err(),
        "the call must keep running"
    );
}

#[test_case("tab.open", json!({"instance_id": "{id}"}))]
#[test_case("lease.acquire", json!({"instance_id": "{id}", "exclusive": true}))]
#[test_case("lease.acquire", json!({"instance_id": "{id}", "tab_id": "{tab}"}))]
#[tokio::test]
async fn an_ended_instance_is_an_invalid_transition(op: &str, input: Value) {
    let (_dir, app) = scratch_app().await;
    let instance = common::instance_row(brr_core::InstanceState::Stopped, None);
    let tab = common::tab_row(instance.id, brr_core::TabState::Closed);
    let (instance_id, tab_id) = (instance.id, tab.id);
    app.store
        .run(move |c| {
            brr_store::instance::insert(c, &instance)?;
            brr_store::tab::insert(c, &tab)
        })
        .await
        .unwrap();
    let input = input
        .to_string()
        .replace("{id}", &instance_id.to_string())
        .replace("{tab}", &tab_id.to_string());

    let result = call(&app, op, serde_json::from_str(&input).unwrap()).await;

    assert!(
        matches!(&result, Err(Error::InvalidTransition { from, .. }) if from == "stopped"),
        "{result:?}"
    );
}

async fn seed_instance(app: &Arc<App>, state: brr_core::InstanceState) -> InstanceId {
    let instance = common::instance_row(state, None);
    let instance_id = instance.id;
    app.store
        .run(move |c| brr_store::instance::insert(c, &instance))
        .await
        .unwrap();

    instance_id
}

#[tokio::test]
async fn stop_checks_the_state_before_the_leases() {
    let (_dir, app) = scratch_app().await;
    let instance_id = seed_instance(&app, brr_core::InstanceState::Attached).await;
    let owner = call_client(ClientKind::Mcp);
    app.leases
        .acquire_tab(&app, &owner, &instance_id, &TabId::new())
        .await
        .unwrap();

    let result = call(
        &app,
        "instance.stop",
        json!({"instance_id": instance_id.to_string()}),
    )
    .await;

    assert!(
        matches!(result, Err(Error::InvalidTransition { .. })),
        "{result:?}"
    );
}

#[tokio::test]
async fn forced_stop_ends_the_holders_calls() {
    let (_dir, app) = scratch_app().await;
    let instance_id = seed_instance(&app, brr_core::InstanceState::Running).await;
    let (owner, tab_id) = (call_client(ClientKind::Mcp), TabId::new());
    let running = hanging_call(&app, &owner, instance_id, tab_id, false);
    settled(async || app.leases.tab_lease(&tab_id).await.is_some()).await;
    let input = json!({"instance_id": instance_id.to_string()});

    let plain = call(&app, "instance.stop", input.clone()).await;
    assert!(matches!(plain, Err(Error::LeaseHeld { .. })), "{plain:?}");

    // No owner task runs the seeded Instance, so the stop itself fails; the leases are gone by then.
    let _ = call(
        &app,
        "instance.stop",
        json!({"instance_id": instance_id.to_string(), "force": true}),
    )
    .await;

    let result = time::timeout(SETTLE, running).await.unwrap().unwrap();
    assert_eq!(result, Err(Error::LeaseLost));
    assert!(app.leases.list(Some(&instance_id), None).await.is_empty());
}
