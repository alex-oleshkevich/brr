use test_case::test_case;

use std::time::{Duration, Instant};

use brr_core::InstanceId;

use super::{PSS_TTL, PssCache, parse_cgroup_free};

const LIMIT_BYTES: u64 = 536_870_912;
const CURRENT_BYTES: u64 = 100_000_000;

#[test_case("max\n", "100\n", None; "unlimited")]
#[test_case("536870912\n", "100000000\n", Some(LIMIT_BYTES - CURRENT_BYTES); "limited")]
#[test_case("100\n", "200\n", Some(0); "over the limit")]
#[test_case("garbage", "1", None; "unreadable")]
fn cgroup_free(max: &str, current: &str, expected: Option<u64>) {
    assert_eq!(parse_cgroup_free(max, current), expected);
}

const BROWSER_PID: u32 = 4242;
const PSS_BYTES: u64 = 31_204 * 1024;

#[test]
fn a_sample_is_shared_until_the_ttl_passes() {
    let (mut cache, instance_id, sampled_at) =
        (PssCache::default(), InstanceId::new(), Instant::now());
    cache.store(instance_id, BROWSER_PID, PSS_BYTES, sampled_at);

    cache.expire(sampled_at + PSS_TTL - Duration::from_millis(1));
    assert_eq!(cache.fresh(&instance_id, BROWSER_PID), Some(PSS_BYTES));

    cache.expire(sampled_at + PSS_TTL);
    assert_eq!(cache.fresh(&instance_id, BROWSER_PID), None);
}

#[test]
fn a_relaunched_browser_is_measured_again() {
    let (mut cache, instance_id) = (PssCache::default(), InstanceId::new());
    cache.store(instance_id, BROWSER_PID, PSS_BYTES, Instant::now());

    assert_eq!(cache.fresh(&instance_id, BROWSER_PID + 1), None);
}
