#!/usr/bin/env bash
# Non-gating: a real SERP is not reproducible. FAIL only when the output is not a search result or a WebFetchFailed.
# env: BRR_RETENTION__FREE_DISK_FLOOR_GB=1
source "$(dirname "$0")/lib.sh"
set -euo pipefail
[[ ${BRR_LIVE_NETWORK:-} == 1 ]] || skip "BRR_LIVE_NETWORK is not 1"
need_chrome

detect_builds
brr settings set fetch.engines '["system"]' >/dev/null

# Sets $note. A block, a timeout or zero results is still a PASS; a wrong shape is not.
search_one() {
    local engine=$1 n blocked timed
    rest POST /v1/web/search "$(jq -nc --arg e "$engine" \
        '{query: "rust programming language", engine: $e, engines: ["system"], timeout: 45000}')"
    if [[ $STATUS == 200 ]]; then
        assert_json '.attempts | type == "array" and all(.[]; .result.outcome | type == "string")' "$engine attempts"
        assert_json '.results | type == "array" and all(.[]; .title and .url and .snippet)' "$engine results"
        n=$(jq -r '.results | length' <<<"$BODY")
        blocked=$(jq -r '[.attempts[] | select(.result.outcome == "blocked") | .result.reason] | unique | join(",")' <<<"$BODY")
        if ((n > 0)); then
            note="$engine: $n results"
            [[ -z $blocked ]] || note="$note (also blocked $blocked)"
        elif [[ -n $blocked ]]; then
            note="$engine: blocked $blocked"
        else
            note="$engine: 0 results, not blocked"
        fi
        return
    fi
    if [[ $STATUS == 502 ]]; then
        assert_json '.code == "WebFetchFailed" and (.details.attempts | type == "array")' "$engine error"
        assert_json 'all(.details.attempts[]; .result.outcome | type == "string")' "$engine error attempts"
        blocked=$(jq -r '[.details.attempts[] | select(.result.outcome == "blocked") | "\(.engine):\(.result.reason)"] | join(",")' <<<"$BODY")
        timed=$(jq -r '.details.timed_out' <<<"$BODY")
        if [[ -n $blocked ]]; then
            note="$engine: blocked $blocked"
        else
            note="$engine: WebFetchFailed timed_out=$timed"
        fi
        return
    fi
    fail "$engine: HTTP $STATUS is not a search result or WebFetchFailed: ${BODY:0:400}"
}

notes=()
for engine in duckduckgo brave google; do
    search_one "$engine"
    notes+=("$note")
done

finish "non-gating: ${notes[*]}"
