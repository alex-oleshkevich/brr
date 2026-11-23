#!/usr/bin/env bash
# MCP call log: navigate-free calls are rows, REST calls and secrets are not, the switch and the age rule.
source "$(dirname "$0")/lib.sh"
set -euo pipefail

MARKER=MARKER-9f2c-live

# List shape matches the other list ops: {calls, next_cursor}. 1000 is the page cap; this script stays under it.
call_ids() {
    rest GET '/v1/mcp/calls?limit=1000'
    [[ $STATUS == 200 ]] || fail "mcp_call.list HTTP $STATUS: ${BODY:0:400}"
    jq -e '.calls | type == "array"' >/dev/null <<<"$BODY" || fail "mcp_call.list has no calls array: ${BODY:0:400}"
    jq -r '.calls[].id' <<<"$BODY" | sort
}

logged_pair() {
    rest GET '/v1/mcp/calls?limit=100'
    jq -e '[.calls[] | select(.tool == "client_list" or .tool == "profile_list")] | length >= 2' >/dev/null <<<"$BODY"
}

cookies_logged() {
    rest GET '/v1/mcp/calls?tool=cookies_set&limit=20'
    jq -e '[.calls[] | select(.tool == "cookies_set")] | length >= 1' >/dev/null <<<"$BODY"
}

# The writer inserts on its own task, so a row that must exist is polled; a row that must not is watched for 2s.
unchanged() { # BEFORE LABEL
    local before=$1 label=$2 end=$((SECONDS + 2)) now
    while ((SECONDS < end)); do
        now=$(call_ids)
        [[ $now == "$before" ]] || fail "$label produced an mcp_call row"
        sleep 0.2
    done
    CHECKS=$((CHECKS + 1))
}

mcp_tool client_list '{}'
assert_eq "$MCP_ERROR" false client_list
mcp_tool profile_list '{}'
assert_eq "$MCP_ERROR" false profile_list
wait_until logged_pair 15

rest GET '/v1/mcp/calls?limit=100'
assert_status 200 mcp_call.list
assert_json '.calls | type == "array"' "mcp_call.list rows"
before=$(call_ids)
rest GET /v1/settings
assert_status 200 "REST settings.get"
rest GET /v1/profiles
assert_status 200 "REST profile.list"
unchanged "$before" "REST"

if have_chrome; then
    detect_builds
    new_profile marker ephemeral
    mcp_tool client_create '{"kind": "mcp", "label": "marker"}'
    marker_client=$(jqv '.id')
    mcp_tool profile_launch "{\"profile\": \"marker\", \"client_id\": \"$marker_client\"}"
    assert_eq "$MCP_ERROR" false profile_launch
    marker_tab=$(jqv '.tab.id')
    marker_instance=$(jqv '.instance.id')
    mcp_tool cookies_set "$(jq -nc --arg p "$MARKER" --arg t "$marker_tab" --arg c "$marker_client" \
        '{tab_id: $t, client_id: $c, cookies: [{name: "k", value: $p, domain: "127.0.0.1", path: "/", expires: -1, httpOnly: false, secure: false, sameSite: "Lax"}]}')"
    assert_eq "$MCP_ERROR" false cookies_set
    wait_until cookies_logged 15
    rest GET '/v1/mcp/calls?tool=cookies_set&limit=20'
    assert_status 200 "cookies_set row"
    cookie_call=$(jq -r '[.calls[] | select(.tool == "cookies_set")][0].id' <<<"$BODY")
    rest GET "/v1/mcp/calls/$cookie_call"
    assert_status 200 "mcp_call.get cookies_set"
    assert_json '.args.cookies[0].value == "[secret]"' "cookie value stored redacted"
    stop_instance "$marker_instance"
fi

ids=$(call_ids)
while IFS= read -r id; do
    [[ -n $id ]] || continue
    rest GET "/v1/mcp/calls/$id"
    assert_status 200 "mcp_call.get $id"
    CHECKS=$((CHECKS + 1))
    [[ $BODY != *"$MARKER"* ]] || fail "mcp call $id contains the password marker"
done <<<"$ids"

out=$(brr --json settings set mcp.log_calls false)
CHECKS=$((CHECKS + 1))
jq -e '.settings.mcp.log_calls == false' >/dev/null <<<"$out" || fail "mcp.log_calls was not cleared: $out"
before=$(call_ids)
mcp_tool profile_list '{}'
assert_eq "$MCP_ERROR" false "profile_list while log_calls is false"
unchanged "$before" "log_calls false"

out=$(brr --json settings set retention.mcp_calls_days 1)
CHECKS=$((CHECKS + 1))
jq -e '.settings.retention.mcp_calls_days == 1' >/dev/null <<<"$out" ||
    fail "retention.mcp_calls_days was not applied: $out"
rest POST '/v1/retention/sweep?dry_run=true'
assert_status 200 "retention dry run"
assert_json '.dry_run == true' "query dry_run"
assert_json '[.groups[] | select(.rule == "mcp_calls_age") | .items[]] | length == 0' \
    "fresh rows are not listed under mcp_calls_age"

finish "MCP rows logged, REST and secrets absent, log_calls false, mcp_calls_age empty"
