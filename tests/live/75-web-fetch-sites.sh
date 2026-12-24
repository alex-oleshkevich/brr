#!/usr/bin/env bash
# A host that blocks Chrome and lets Camoufox through: the second fetch starts with Camoufox.
# env: BRR_RETENTION__FREE_DISK_FLOOR_GB=1
source "$(dirname "$0")/lib.sh"
set -euo pipefail
need_chrome
need_camoufox

detect_builds
seed_camoufox
brr settings set fetch.engines '["system","camoufox"]' >/dev/null

HTTP_PORT=$(free_port)
python3 - "$HTTP_PORT" <<'PY' &
import http.server, sys

class Handler(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        blocked = "Chrome/" in self.headers.get("User-Agent", "")
        self.send_response(403 if blocked else 200)
        self.send_header("Content-Type", "text/html")
        self.end_headers()
        self.wfile.write(b"<title>Shop</title><main><h1>Welcome</h1></main>")

    def log_message(self, *args):
        pass

http.server.ThreadingHTTPServer(("127.0.0.1", int(sys.argv[1])), Handler).serve_forever()
PY
SLOW_PIDS+=($!)
wait_until "(echo > /dev/tcp/127.0.0.1/$HTTP_PORT) 2>/dev/null" 10

fetch() { # HOST [ENGINES]
    rest POST /v1/web/fetch "$(jq -nc --arg u "http://$1:$HTTP_PORT/" --argjson e "${2:-null}" '{url: $u, engines: $e, proxy: "off"}')"
    assert_status 200 "fetch $1"
    echo "$1 ${2:-default}: $(jq -c '[.attempts[] | {engine, outcome: .result.outcome, ms}]' <<<"$BODY")" >&2
}

fetch 127.0.0.1
assert_json '[.attempts[] | [.engine, .result.outcome]] == [["system", "blocked"], ["camoufox", "ok"]]' "first fetch falls through to camoufox"
fetch 127.0.0.1
assert_json '[.attempts[] | [.engine, .result.outcome]] == [["camoufox", "ok"]]' "second fetch starts with camoufox"
fetch localhost
assert_json '.attempts[0].engine == "system"' "another host keeps the configured order"
fetch 127.0.0.1 '["system","camoufox"]'
assert_json '.attempts[0].engine == "system"' "explicit engines are not reordered"

finish "the browser that got through goes first on that host only"
