use brr_core::{InstanceId, ProfileId};
use tokio::time::Instant;

use super::{POOL_BACKOFF_BASE, Pool};

const ROOM: usize = 20;

fn open_everywhere(_: &InstanceId) -> Option<usize> {
    Some(1)
}

fn pool_of(profile_id: ProfileId, contexts: &[usize]) -> (Pool, Vec<InstanceId>) {
    let mut pool = Pool::default();
    let ids: Vec<InstanceId> = contexts.iter().map(|_| InstanceId::new()).collect();
    for (instance_id, count) in ids.iter().zip(contexts) {
        pool.track(*instance_id, profile_id, *count);
    }

    (pool, ids)
}

#[test]
fn reserve_picks_the_member_with_the_fewest_contexts_and_counts_it() {
    let profile_id = ProfileId::new();
    let (mut pool, ids) = pool_of(profile_id, &[2, 0, 1]);

    let picked = pool.reserve(&profile_id, ROOM, open_everywhere);

    assert_eq!(picked, Some(ids[1]));
    assert_eq!(pool.members[&ids[1]].contexts, 1);
}

#[test]
fn expire_never_takes_a_member_with_contexts_and_always_takes_foreign_ones() {
    let (pool_profile, other) = (ProfileId::new(), ProfileId::new());
    let (mut pool, ids) = pool_of(pool_profile, &[1]);
    pool.track(InstanceId::new(), other, 0);
    let foreign = *pool.members.keys().find(|id| **id != ids[0]).unwrap();

    assert!(!pool.expire(&ids[0], Some(&pool_profile), 0));
    // The pool is empty of its own members, yet the other Profile's Instance does not count.
    assert!(pool.expire(&foreign, Some(&pool_profile), 5));
    assert_eq!(pool.count(&pool_profile), 1);
}

#[test]
fn retain_alive_drops_members_whose_instance_is_gone() {
    let profile_id = ProfileId::new();
    let (mut pool, ids) = pool_of(profile_id, &[0, 0, 0]);

    pool.retain_alive(|instance_id| *instance_id != ids[1]);

    assert_eq!(pool.count(&profile_id), 2);
    assert!(!pool.members.contains_key(&ids[1]));
}

#[test]
fn a_crash_soon_after_the_start_delays_the_refill_and_doubles() {
    let profile_id = ProfileId::new();
    let (mut pool, ids) = pool_of(profile_id, &[0, 0, 0]);
    let now = Instant::now();

    assert!(pool.forget(&ids[0], true, now));
    assert_eq!(pool.refill_at, Some(now + POOL_BACKOFF_BASE));
    assert_eq!(pool.backing_off(now), Some(now + POOL_BACKOFF_BASE));
    assert_eq!(pool.backing_off(now + POOL_BACKOFF_BASE), None);

    assert!(pool.forget(&ids[1], true, now));
    assert_eq!(pool.refill_at, Some(now + POOL_BACKOFF_BASE * 2));
}
