#!/usr/bin/env bash
# A disabled MCP tool is unlisted and uncallable over HTTP and stdio; REST is unchanged.
# env: BRR_RETENTION__FREE_DISK_FLOOR_GB=1
source "$(dirname "$0")/lib.sh"
set -euo pipefail

out=$(brr --json settings set mcp.disabled_tools '["evaluate"]')
CHECKS=$((CHECKS + 1))
jq -e '.settings.mcp.disabled_tools == ["evaluate"]' >/dev/null <<<"$out" ||
    fail "settings set did not disable evaluate: $out"

mcp_http tools/list '{}'
assert_eq "$MCP_STATUS" 200 "tools/list"
CHECKS=$((CHECKS + 1))
jq -e '.result.tools | map(.name) | index("profile_list") != null and index("evaluate") == null' >/dev/null <<<"$MCP_RAW" ||
    fail "HTTP tools/list still has evaluate, or lost profile_list"

mcp_tool evaluate '{"expression": "1+1"}'
assert_eq "$MCP_ERROR" true "evaluate over HTTP"
CHECKS=$((CHECKS + 1))
[[ $MCP_TEXT == *"disabled in Settings"* ]] || fail "HTTP evaluate error lacks the Settings phrase: $MCP_TEXT"
assert_json '.code == "InvalidArgument"' "disabled tool is InvalidArgument"

# stdio: one Client per process, same driving as 09-mcp.sh.
in=$SCRATCH/mcp.in
out=$SCRATCH/mcp.out
mkfifo "$in"
"$BRR_BIN" mcp <"$in" >"$out" 2>/dev/null &
mcp_pid=$!
exec 3>"$in"
send() { echo "$1" >&3; }
reply() { # ID
    wait_until "jq -e 'select(.id == $1)' \"$out\" >/dev/null 2>&1" 20
    BODY=$(jq -c "select(.id == $1)" "$out")
}
send '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-06-18","capabilities":{},"clientInfo":{"name":"live","version":"0"}}}'
reply 1
send '{"jsonrpc":"2.0","method":"notifications/initialized"}'
send '{"jsonrpc":"2.0","id":2,"method":"tools/list","params":{}}'
reply 2
assert_json '[.result.tools[] | select(.name == "evaluate")] | length == 0' "stdio tools/list hides evaluate"
assert_json '[.result.tools[] | select(.name == "profile_list")] | length == 1' "stdio tools/list still has profile_list"
send '{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"evaluate","arguments":{"expression":"1+1"}}}'
reply 3
assert_json '.result.isError == true' "stdio evaluate isError"
CHECKS=$((CHECKS + 1))
[[ $(jq -r '.result.content[0].text' <<<"$BODY") == *"disabled in Settings"* ]] ||
    fail "stdio evaluate error lacks the Settings phrase: $(jq -r '.result.content[0].text' <<<"$BODY")"
exec 3>&-
wait_until "! kill -0 $mcp_pid 2>/dev/null" 10

rest GET /v1/mcp/tools
assert_status 200 mcp.tools
assert_json '.tools[] | select(.name == "evaluate") | .enabled == false' "mcp.tools shows evaluate disabled"

rc=0
brr settings set mcp.disabled_tools '["not_a_tool"]' >/dev/null 2>&1 || rc=$?
assert_eq "$rc" 2 "unknown tool in mcp.disabled_tools is InvalidArgument"
rest GET /v1/mcp/tools
assert_json '.tools[] | select(.name == "evaluate") | .enabled == false' "the rejected set left evaluate disabled"

rest_part="REST evaluate skipped (no browser)"
if have_chrome; then
    detect_builds
    new_profile eval-rest ephemeral
    launch eval-rest
    tab=$(jqv .tab.id)
    instance=$(jqv .instance.id)
    tab_call "$tab" evaluate '{"expression": "1+1"}'
    assert_status 200 "REST evaluate while the MCP tool is disabled"
    assert_json '.result == 2' "REST evaluate ran"
    stop_instance "$instance"
    rest_part="REST evaluate still works"
fi

finish "evaluate hidden and rejected over HTTP and stdio, unknown tool exits 2; $rest_part"
