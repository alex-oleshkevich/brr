use brr_core::TabId;

use super::Producers;

#[tokio::test]
async fn finished_producers_leave_the_ending_map() {
    let mut aborted = tokio::spawn(std::future::pending::<()>());
    aborted.abort();
    let _ = (&mut aborted).await;
    let running = tokio::spawn(std::future::pending::<()>());
    let (ended_tab, running_tab) = (TabId::new(), TabId::new());
    let mut producers = Producers::default();
    producers.ending.insert(ended_tab, aborted);
    producers.ending.insert(running_tab, running);

    producers.drop_finished();

    assert!(!producers.ending.contains_key(&ended_tab));
    assert!(producers.ending.contains_key(&running_tab));
}
