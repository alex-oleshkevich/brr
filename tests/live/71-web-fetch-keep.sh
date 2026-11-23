#!/usr/bin/env bash
# Kept fetch Tab follows the normal idle flow. Idle timeouts count whole minutes, so this runs a few minutes.
# The override is applied before keep: the Instance copies the Profile's idle at launch and aims its timer then.
# env: BRR_RETENTION__FREE_DISK_FLOOR_GB=1
source "$(dirname "$0")/lib.sh"
set -euo pipefail
need_chrome

detect_builds
brr settings set fetch.engines '["system"]' >/dev/null
http_server "$(dirname "$0")/fixtures/web"
article=http://127.0.0.1:$HTTP_PORT/article.html

# The fetch Profile is created on demand; it has to exist before its idle can be overridden.
rest POST /v1/web/fetch "$(jq -nc --arg u "$article" '{url: $u}')"
assert_status 200 "fetch creates the profile"
rest GET /v1/profiles/fetch
assert_status 200 "fetch profile"
profile_set fetch '.idle = {tab_min: 1, instance_min: 2, grace_s: 5}'
assert_json '.settings.idle.tab_min == 1 and .settings.idle.instance_min == 2 and .settings.idle.grace_s == 5' \
    "fetch profile idle overrides"

rest POST /v1/web/fetch "$(jq -nc --arg u "$article" '{url: $u, keep: true}')"
assert_status 200 "web.fetch keep"
assert_json '.tab_id != null and .instance_id != null' "keep returns the tab and instance"
tab=$(jqv .tab_id)
instance=$(jqv .instance_id)
rest GET "/v1/instances/$instance/tabs"
assert_status 200 "tabs of the kept instance"
assert_json ".tabs | length == 1 and .[0].id == \"$tab\"" "the kept instance has one Tab"
rest GET "/v1/tabs/$tab"
assert_json ".url == \"$article\"" "kept tab is still the article"
rest GET "/v1/instances/$instance"
assert_status 200 "kept instance"
data_dir=$(jq -r '.data_dir // empty' <<<"$BODY")
CHECKS=$((CHECKS + 1))
[[ -n $data_dir && -d $data_dir ]] || fail "kept instance has no data dir: ${data_dir:-<empty>}"

blank() {
    rest GET "/v1/tabs/$tab"
    jq -e '.url == "about:blank" and .closed_at == null' >/dev/null <<<"$BODY"
}
wait_until blank 200

reaped() {
    rest GET "/v1/instances/$instance"
    jq -e '.state == "stopped" and .end_reason == "reaped"' >/dev/null <<<"$BODY"
}
wait_until reaped 300
CHECKS=$((CHECKS + 1))
[[ ! -e $data_dir ]] || fail "ephemeral data dir survives reaping: $data_dir"

finish "kept tab blanked after ~1 min, instance reaped after ~2 min + grace"
