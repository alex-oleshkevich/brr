use test_case::test_case;

use super::{LocalTime, next_local_time_with};

const HOUR_MS: i64 = 3_600_000;
const DAY_MS: i64 = 86_400_000;

const CET_MS: i64 = HOUR_MS;
const CEST_MS: i64 = 2 * HOUR_MS;
// 2024-03-31 01:00 UTC and 2024-10-27 01:00 UTC: Berlin's 2024 DST transitions.
const BERLIN_SPRING_FORWARD_UTC: i64 = 1_711_846_800_000;
const BERLIN_FALL_BACK_UTC: i64 = 1_729_990_800_000;
// 2024-03-31 03:30 CEST (01:30 UTC), the day Berlin springs forward.
const SPRING_FORWARD_NOW: i64 = 1_711_848_600_000;
// 2024-10-27 03:30 CET (02:30 UTC), the day Berlin falls back.
const FALL_BACK_NOW: i64 = 1_729_996_200_000;
const THREE_THIRTY: LocalTime = LocalTime {
    hour: 3,
    minute: 30,
};

fn berlin_offset(ts: i64) -> i64 {
    if (BERLIN_SPRING_FORWARD_UTC..BERLIN_FALL_BACK_UTC).contains(&ts) {
        CEST_MS
    } else {
        CET_MS
    }
}

#[test_case(SPRING_FORWARD_NOW)]
#[test_case(FALL_BACK_NOW)]
fn daily_time_keeps_local_wall_clock_across_dst(now: i64) {
    let next = next_local_time_with(berlin_offset, now, THREE_THIRTY, None);

    // Both targets are 03:30 local on the next day, which is exactly 24 h later in these zones.
    assert_eq!(next, now + DAY_MS);
    assert_eq!(
        (next + berlin_offset(next)).rem_euclid(DAY_MS),
        3 * HOUR_MS + 30 * 60_000
    );
}
