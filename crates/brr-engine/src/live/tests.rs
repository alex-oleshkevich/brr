use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use brr_core::TargetId;
use serde_json::json;
use tokio::sync::{Notify, mpsc};

use super::{Live, Shared};
use crate::Chromium;
use crate::common::EVENTS_QUEUE;
use crate::tests::fake_cdp;

const ATTACH_METHOD: &str = "Target.attachToTarget";
const ATTACH_WAIT: Duration = Duration::from_secs(10);
const SESSION: &str = "S1";
const TARGET: &str = "T1";

#[tokio::test]
async fn a_cancelled_attach_is_not_attached_again() {
    let (cdp, cdp_events, mut peer) = fake_cdp();
    let (events_tx, _events) = mpsc::channel(EVENTS_QUEUE);
    let stop = Arc::new(Notify::new());
    let shared = Arc::new(Shared::default());
    let chromium = Chromium::connect(
        cdp,
        cdp_events,
        events_tx,
        stop.clone(),
        Vec::new(),
        shared.clone(),
    );
    let live = Live {
        chromium,
        shared,
        stop,
    };
    let target_id = TargetId(TARGET.to_owned());

    let first = tokio::spawn({
        let (live, target_id) = (live.clone(), target_id.clone());
        async move { live.attach_tab(&target_id).await }
    });
    let request = peer.read().await;
    assert_eq!(request["method"], ATTACH_METHOD);
    first.abort();
    assert!(first.await.unwrap_err().is_cancelled());

    let attaches = Arc::new(AtomicUsize::new(1));
    let counted = attaches.clone();
    tokio::spawn(async move {
        peer.answer(&request, json!({ "sessionId": SESSION })).await;
        loop {
            let request = peer.read().await;
            if request["method"] == ATTACH_METHOD {
                counted.fetch_add(1, Ordering::SeqCst);
            }
            peer.answer(&request, json!({})).await;
        }
    });

    tokio::time::timeout(ATTACH_WAIT, live.attach_tab(&target_id))
        .await
        .unwrap()
        .unwrap();

    assert_eq!(attaches.load(Ordering::SeqCst), 1);
    assert_eq!(live.chromium.session_ids().len(), 1);
}
