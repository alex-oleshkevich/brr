#!/usr/bin/env bash
# Web fetch over CLI, REST and MCP: a local article, a generated PDF, paging, and a skipped engine.
# The scratch daemon has no fingerprint-chromium or camoufox; BRR_TEST_CHROME is the system Build.
# env: BRR_RETENTION__FREE_DISK_FLOOR_GB=1
source "$(dirname "$0")/lib.sh"
set -euo pipefail
need_chrome

HEADING='Fetch article heading'
NAV='NAV-ONLY-7f3a'
ASIDE='IN-ARTICLE-ASIDE-7f3a'
FOOTER='FOOTER-ONLY-7f3a'
PDF_TEXT='FETCHPDFTEXT'
END_MARKER='END-MARKER-big-page'
PAGE_CAP=30

detect_builds
out=$(brr --json settings set fetch.engines '["system"]' fetch.page_kb 16)
CHECKS=$((CHECKS + 1))
jq -e '.settings.fetch.engines == ["system"] and .settings.fetch.page_kb == 16' >/dev/null <<<"$out" ||
    fail "fetch settings were not applied: $out"

# Offsets are measured, not guessed: a hand-written xref drifts by one newline.
write_pdf() { # PATH TEXT
    local path=$1 text=$2 dir=$SCRATCH/pdfbuild stream len
    rm -rf "$dir"
    mkdir -p "$dir"
    stream="BT /F1 12 Tf 72 720 Td (${text}) Tj ET"
    printf '%s\n' "$stream" >"$dir/stream"
    len=$(wc -c <"$dir/stream" | tr -d '[:space:]')
    printf '%s\n' '%PDF-1.4' >"$dir/head"
    printf '%s\n' '1 0 obj' '<< /Type /Catalog /Pages 2 0 R >>' 'endobj' >"$dir/o1"
    printf '%s\n' '2 0 obj' '<< /Type /Pages /Kids [3 0 R] /Count 1 >>' 'endobj' >"$dir/o2"
    printf '%s\n' '3 0 obj' '<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>' 'endobj' >"$dir/o3"
    {
        printf '%s\n' '4 0 obj' "<< /Length ${len} >>" 'stream'
        cat "$dir/stream"
        printf '%s\n' 'endstream' 'endobj'
    } >"$dir/o4"
    printf '%s\n' '5 0 obj' '<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>' 'endobj' >"$dir/o5"
    local off1 off2 off3 off4 off5 xref
    off1=$(wc -c <"$dir/head" | tr -d '[:space:]')
    off2=$((off1 + $(wc -c <"$dir/o1" | tr -d '[:space:]')))
    off3=$((off2 + $(wc -c <"$dir/o2" | tr -d '[:space:]')))
    off4=$((off3 + $(wc -c <"$dir/o3" | tr -d '[:space:]')))
    off5=$((off4 + $(wc -c <"$dir/o4" | tr -d '[:space:]')))
    xref=$((off5 + $(wc -c <"$dir/o5" | tr -d '[:space:]')))
    {
        cat "$dir/head" "$dir/o1" "$dir/o2" "$dir/o3" "$dir/o4" "$dir/o5"
        printf '%s\n' 'xref' '0 6'
        printf '%010d 65535 f \n' 0
        printf '%010d 00000 n \n' "$off1" "$off2" "$off3" "$off4" "$off5"
        printf '%s\n' 'trailer' '<< /Size 6 /Root 1 0 R >>' 'startxref' "$xref" '%%EOF'
    } >"$path"
}

write_big() { # PATH
    local path=$1 i j chunk line
    chunk='lorem ipsum dolor sit amet consectetur adipiscing elit sed do eiusmod tempor '
    line=
    for ((j = 0; j < 6; j++)); do line+="$chunk"; done
    {
        echo '<!doctype html><html><head><meta charset="utf-8"><title>Big</title></head><body>'
        echo '<h1>BIG-PAGE-HEADING</h1>'
        for ((i = 1; i <= 100; i++)); do
            printf '<p>Paragraph %s %s</p>\n' "$i" "$line"
        done
        echo "<p>${END_MARKER}</p>"
        echo '</body></html>'
    } >"$path"
}

site=$SCRATCH/site
mkdir -p "$site"
cp "$(dirname "$0")/fixtures/web/article.html" "$site/article.html"
write_pdf "$site/doc.pdf" "$PDF_TEXT"
write_big "$site/big.html"
http_server "$site"
base=http://127.0.0.1:$HTTP_PORT
article=$base/article.html
pdf=$base/doc.pdf
big=$base/big.html

fetch_settled() {
    local out
    out=$(brr instance list --limit 1000 --json)
    jq -e --arg id "$FETCH_ID" '[.instances[] | select(.profile_id == $id and (.state == "queued" or .state == "starting" or .state == "running" or .state == "idle" or .state == "reaping" or .state == "stopping"))] | length == 0' >/dev/null <<<"$out"
}

settle() {
    wait_until fetch_settled 20
}

instance_count() {
    brr instance list --limit 1000 --json | jq -r '.instances | length'
}

# --- CLI YAML: article heading kept, site nav and footer dropped.
yaml=$(brr web fetch "$article") || fail "brr web fetch failed"
CHECKS=$((CHECKS + 1))
[[ $yaml == *"snapshot: |"* ]] || fail "CLI YAML has no snapshot block"
CHECKS=$((CHECKS + 1))
[[ $yaml == *"$HEADING"* && $yaml == *"$ASIDE"* ]] || fail "CLI YAML lacks the article heading or aside"
CHECKS=$((CHECKS + 1))
[[ $yaml != *"$NAV"* && $yaml != *"$FOOTER"* ]] || fail "CLI YAML still has the site nav or footer"
rest GET /v1/profiles/fetch
assert_status 200 "fetch profile"
FETCH_ID=$(jq -r .id <<<"$BODY")
settle

# --- REST JSON.
rest POST /v1/web/fetch "$(jq -nc --arg u "$article" '{url: $u}')"
assert_status 200 web.fetch
assert_json '.status == 200 and .engine == "system" and .content_type == "page"' "fetch JSON"
assert_json '.attempts[0].result.outcome == "ok"' "first attempt ok"
assert_json ".text | contains(\"$HEADING\") and contains(\"$ASIDE\") and (contains(\"$NAV\") | not) and (contains(\"$FOOTER\") | not)" \
    "REST text keeps the article and drops the chrome"
settle

# --- MCP: one text block, and the tool advertises no output schema.
mcp_http tools/list '{}'
assert_eq "$MCP_STATUS" 200 "tools/list"
CHECKS=$((CHECKS + 1))
jq -e '.result.tools | map(.name) | index("web_fetch") != null' >/dev/null <<<"$MCP_RAW" ||
    fail "tools/list lacks web_fetch"
CHECKS=$((CHECKS + 1))
jq -e '.result.tools[] | select(.name == "web_fetch") | has("outputSchema") | not' >/dev/null <<<"$MCP_RAW" ||
    fail "web_fetch advertises an outputSchema"
mcp_tool web_fetch "$(jq -nc --arg u "$article" '{url: $u}')"
assert_eq "$MCP_ERROR" false web_fetch
CHECKS=$((CHECKS + 1))
jq -e '.result.content | length == 1 and .[0].type == "text"' >/dev/null <<<"$MCP_RAW" ||
    fail "web_fetch did not return one text block: ${MCP_RAW:0:400}"
CHECKS=$((CHECKS + 1))
[[ $MCP_TEXT == *"snapshot: |"* && $MCP_TEXT == *"$HEADING"* && $MCP_TEXT != *"$NAV"* ]] ||
    fail "MCP text is not the article YAML"
settle

# --- An uninstalled source is skipped; the chain continues on system Chrome.
rest POST /v1/web/fetch "$(jq -nc --arg u "$article" '{url: $u, engines: ["camoufox", "system"]}')"
assert_status 200 "fetch with a missing engine first"
assert_json '.attempts[0].engine == "camoufox" and .attempts[0].result.outcome == "skipped" and .attempts[0].result.reason == "not_installed"' \
    "camoufox skipped not_installed"
assert_json '.attempts[1].engine == "system" and .attempts[1].result.outcome == "ok" and .engine == "system"' \
    "system attempt ok"
settle

# --- PDF text.
rest POST /v1/web/fetch "$(jq -nc --arg u "$pdf" '{url: $u}')"
assert_status 200 "fetch pdf"
assert_json ".content_type == \"pdf\" and (.text | contains(\"$PDF_TEXT\"))" "pdf text"
settle

# --- A page larger than fetch.page_kb pages; following the cursor launches nothing.
rest POST /v1/web/fetch "$(jq -nc --arg u "$big" '{url: $u}')"
assert_status 200 "big page"
assert_json '.next_cursor | type == "string" and length > 0' "big page sets next_cursor"
assert_json ".text | contains(\"$END_MARKER\") | not" "page 1 is not the whole snapshot"
page_bytes=$(jq -j .text <<<"$BODY" | wc -c | tr -d '[:space:]')
CHECKS=$((CHECKS + 1))
((page_bytes <= 16 * 1024)) || fail "page 1 is ${page_bytes} bytes, over fetch.page_kb"
total=$(jq -r .total_bytes <<<"$BODY")
: >"$SCRATCH/joined"
jq -j .text <<<"$BODY" >>"$SCRATCH/joined"
settle
before=$(instance_count)
cursor=$(jq -r .next_cursor <<<"$BODY")
page=1
while [[ -n $cursor ]]; do
    page=$((page + 1))
    ((page <= PAGE_CAP)) || fail "paging did not end after $PAGE_CAP pages"
    rest POST /v1/web/fetch "$(jq -nc --arg u "$big" --arg c "$cursor" '{url: $u, cursor: $c}')"
    assert_status 200 "cursor page $page"
    assert_json '.attempts == []' "cursor follow launches nothing"
    jq -j .text <<<"$BODY" >>"$SCRATCH/joined"
    cursor=$(jq -r '.next_cursor // empty' <<<"$BODY")
done
CHECKS=$((CHECKS + 1))
((page >= 2)) || fail "expected more than one page, got $page"
CHECKS=$((CHECKS + 1))
grep -q "$END_MARKER" "$SCRATCH/joined" || fail "following the cursor did not return the rest"
got=$(wc -c <"$SCRATCH/joined" | tr -d '[:space:]')
assert_eq "$got" "$total" "joined pages equal total_bytes"
after=$(instance_count)
assert_eq "$after" "$before" "cursor follow changed the instance list"
settle

finish "article YAML and JSON, MCP text, skipped camoufox, PDF text, paged without a new instance"
