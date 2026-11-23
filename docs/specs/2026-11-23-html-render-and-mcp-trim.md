# Render posted HTML, trim the MCP tool list, one MCP tool picker

Status: approved by the user 2026-11-23 (answers to the planning form: HTML plan OK, "aggressive" cut,
improve the picker's UI/UX). Orchestrated by the agent that wrote this file.

## 1. Current state (checked against the tree 2026-11-23)

- One-shot captures: `crates/brr-daemon/src/ops/oneshot.rs:6-95` registers `oneshot.{screenshot,pdf,
  mhtml,markdown,content,links}` with input `brr_core::capture::CaptureParams`
  (`crates/brr-core/src/capture/mod.rs:300-347`, `url: String` required, `css`/`js` already exist and
  run after load through `page.cleanup`, `services/oneshot/mod.rs:452-461`).
- `CaptureParams::check_url` (`capture/mod.rs:417-428`) already accepts `data:` URLs, so HTML can be
  rendered today only by hand-building a data URL.
- REST: `crates/brr-daemon/src/http/oneshot.rs` serves `GET|POST /v1/{screenshot,pdf,…}`; the body must
  be a JSON object (`http/ops.rs:206-230 assemble` → `body_object`). An inline result is returned as raw
  bytes with its MIME type (`http/oneshot.rs:83-104 respond`).
- MCP: `crates/brr-daemon/src/mcp/mod.rs:259-268 success` answers every non-web op with
  `CallToolResult::structured(value)`, so `oneshot_screenshot` hands the agent a base64 string inside
  JSON, which it cannot look at.
- MCP tools: 172 ops carry `mcp_tool: Some(..)`. Per-tool switch `mcp.disabled_tools`
  (`brr-core/src/settings/mod.rs:232-238`) and toolsets `mcp.default_toolsets` both filter
  `tools/list` (`mcp/mod.rs:207-222`). Measured on aresa: 57 tools disabled, `tools/list` over `/mcp`
  returns 115 — the server filter works.
- The "I always get them all" report: measured causes are (a) `~/.local/bin/brr` and the local daemon on
  :9898 are 0.1.0, which predates the picker; (b) a connected MCP client keeps its tool list until it
  reconnects; (c) the UI shows two overlapping switches (toolsets in "Tools for agents", per-tool in
  "MCP tools"); a tool shown as checked can still be hidden because its toolset is off (aresa:
  `build_available` checked while `builds` is not a default toolset).

## 2. What this plan adds

1. `html` input on every one-shot op, REST raw `text/html` bodies, and MCP image/PDF content blocks.
2. 84 ops lose their MCP tool (REST and CLI keep them). 88 MCP tools remain.
3. One merged MCP tool picker in Settings › Agents.

## 3. Types and data formats

```rust
// crates/brr-core/src/capture/mod.rs
pub struct CaptureParams {
    pub url: Option<String>,   // was String; exactly one of url / html
    pub html: Option<String>,  // a whole document; rendered as the page
    // … every other field unchanged
}

const MAX_HTML_BYTES: usize = /* measured, see §5 */;
```

Validation (`CaptureParams::validate`, replaces `check_url`):

| input | error (`invalid_argument`) |
|---|---|
| neither `url` nor `html` | field `url`: `give url or html` |
| both | field `html`: `give url or html, not both` |
| `html` empty | field `html`: `must not be empty` |
| `html` over `MAX_HTML_BYTES` | field `html`: `at most N MiB; host the page and pass url` |
| `url` with a bad scheme | unchanged |

Loading: `html` becomes `data:text/html;charset=utf-8;base64,<base64(html)>` and goes through the
existing `app.instances.navigate` call, so `wait_until`, `wait_for`, `delay`, `css`, `js`, `hide`,
`remove`, `block`, emulation and the timeout behave exactly as for a URL. Relative URLs in the HTML do
not resolve; a `<base href>` in the HTML fixes that (documented, not coded).

REST (`http/oneshot.rs serve`): a POST whose `Content-Type` is `text/html` (any parameters) takes the
body as `html` and every option from the query string; a JSON body keeps working unchanged.

```
curl -X POST 'http://localhost:9898/v1/screenshot?full_page=true&format=png' \
     -H 'Content-Type: text/html' --data-binary @page.html -o shot.png
curl -X POST http://localhost:9898/v1/pdf -H 'Content-Type: application/json' \
     -d '{"html":"<h1>Invoice</h1>","css":"h1{color:red}","paper":"a4"}' -o out.pdf
```

MCP (`mcp/mod.rs success`): for `oneshot.screenshot` and `oneshot.pdf` (and the tab `screenshot`/`pdf`
tools if they return the same `Delivery`), when the result carries inline bytes:

- `image/*` → `ContentBlock::image(base64, mime)`
- `application/pdf` → an embedded resource blob with `mimeType: application/pdf`

plus `structured_content` = the `Delivery` JSON **without** `inline_base64` (the bytes are sent once).
A stored result (`url` set) stays structured JSON as today.

## 4. MCP tool trim

These ops get `mcp_tool: None`; their REST route and CLI path stay. The list is the 57 disabled on aresa
plus the "aggressive" additions the user approved.

```
artifact.delete
backup.create backup.delete backup.list_all backup.restore
bitwarden.connect bitwarden.disconnect bitwarden.items bitwarden.link bitwarden.status bitwarden.sync
build.detect build.get build.install build.list build.remove
captcha.balance captcha.settings_get captcha.settings_set captcha.stats
credential.create credential.delete credential.import credential.update
events.list events.watch
extension.add extension.list extension.remove extension.update
host.check host.create host.delete host.get host.list host.update
limits.get limits.set
login_check.create login_check.delete login_check.list login_check.run login_check.update
mcp.tools mcp_call.get mcp_call.list
oauth_grant.list oauth_grant.revoke
pool.create pool.delete pool.list pool.update
profile.bookmarks_export profile.bookmarks_import profile.cookies_export profile.cookies_import
profile.export profile.extensions_get profile.extensions_set profile.import profile.reapply_template
proxy.check proxy.create proxy.delete proxy.import proxy.list proxy.update
retention.get retention.set retention.sweep
settings.get settings.set
storage.backend_get storage.backend_set storage.backend_test
system.info
template.create template.delete template.get template.list template.save_from_profile template.update
usage.history usage.traffic
```

Kept outside the `browser` and `web` toolsets: `admission.queue backup.list build.available
captcha.solves client.create client.end client.list credential.list instance.* lease.*
profile.create profile.delete profile.get profile.list profile.update storage.usage system.doctor`.

`mcp.tools` loses its MCP tool only; `brr mcp` keeps calling the op over the socket
(`mcp/forward.rs:12 MCP_TOOLS_OP`).

Stale names: a `mcp.disabled_tools` entry naming a removed tool is ignored by `tools/list` (it matches
nothing). The UI drops names that are not in `/v1/mcp/tools` when it writes the setting, so saving does
not hit `unknown tool` from `ops/settings.rs:178 check_disabled_tools`.

## 5. Remote facts

- Chromium data-URL navigation size limit: **measured 2026-11-23** against Chromium 1254 (Playwright
  build; `BRR_TEST_CHROME` and `BRR_TEST_CAMOUFOX` were not installed on this machine) with
  `Page.navigate` through `POST /v1/screenshot`: 1 MiB of HTML (1.33 MiB URL) renders; 2 MiB of HTML
  (2.67 MiB URL) fails with `net::ERR_ABORTED`, the `url::kMaxURLChars` 2 MiB cap. So data URLs work
  at 1 MiB and `MAX_HTML_BYTES` is 1 MiB; no `about:blank` + `document.write` fallback needed.
  Camoufox 158.0.1-beta.41 **measured 2026-11-23** on aresa: exactly 1 MiB of HTML renders and its
  script runs. The deployed fingerprint/Chromium `oneshot` profile renders the same document.
- rmcp 3.9.0 (`Cargo.lock`): `ContentBlock::image(data, mime)` and
  `ContentBlock::resource(ResourceContents::blob(data, uri).with_mime_type(mime))` exist;
  `CallToolResult::structured(value)` fills `structured_content`, and `content` is a public field.

## 6. Picker UI (Settings › Agents)

One section, "MCP tools", replaces "Tools for agents" + "MCP tools"
(`web/src/lib/settings/sections/Agents.svelte:359-439`).

```
MCP tools                                         [ Filter tools        ]
Agents see 41 of 88 tools. Agents connected now get the change when they reconnect.
REST and the CLI can call every tool. A client can pass ?toolsets= to pick its own.

[■] browser   60/60  ▾   Tab tools, one-shot captures, artifacts.
     [x] navigate   Open a URL in a Tab …
[–] instances 10/15  ▸   Clients, instances, leases, admission.
[ ] profiles   0/6   ▸   Profiles and backups.          (dimmed: not offered)
```

Rules:

- A group exists only for a toolset that has at least one MCP tool, ordered by `TOOLSETS`.
- Group checkbox state: **off** = toolset not in `mcp.default_toolsets`; **on** = in it and no tool
  disabled; **mixed** = in it and some disabled. Click on off/mixed → add the toolset and enable all its
  tools; click on on → remove the toolset.
- Tool checkbox: checked = toolset offered and tool not disabled. Checking a tool in an off toolset adds
  the toolset and disables every other tool of that group ("only this one").
- Count is effective: tools an agent sees (0 when the toolset is off). Header total = sum.
- Writes to `mcp.disabled_tools` keep only names present in `/v1/mcp/tools`.
- Env-locked settings stay read-only with the existing notes; "Pick at least one toolset" stays.

## 7. Flows

```mermaid
sequenceDiagram
  participant C as curl / agent
  participant H as http/oneshot.rs or mcp/mod.rs
  participant S as services/oneshot run()
  participant B as browser
  C->>H: POST /v1/screenshot (text/html body + query) | tools/call oneshot_screenshot {html}
  H->>S: CaptureParams{html, …}.validate()
  S->>B: navigate(data:text/html;base64,…) wait_until
  S->>B: wait_for / delay / cleanup(css, js) / capture
  S-->>H: Delivery{mime, inline_base64}
  H-->>C: image/png bytes | ContentBlock::image + structured (no base64)
```

## 8. Acceptance criteria

AC-1 As an API user, I want to POST HTML and get a PNG back, so that I can render templates in one call.
GIVEN a running daemon WHEN `POST /v1/screenshot` with `Content-Type: text/html` and a body containing
`<style>` and `<script>` that changes the DOM THEN 200, `Content-Type: image/png`, the image shows the
script's change. Verify by: integration test in `crates/brr-daemon/tests/it/oneshot.rs` (BRR_TEST_CHROME).

AC-2 As an API user, I want a JSON body with `html` + `css` + `js` to give a PDF, so that I can print
documents. GIVEN Chromium WHEN `POST /v1/pdf {"html":…,"css":…}` THEN 200 `application/pdf` starting
`%PDF`. Verify by: integration test.

AC-3 As an agent, I want `oneshot_screenshot {html}` to return an image I can see. GIVEN MCP
WHEN called THEN `content[0].type == "image"`, `mimeType` `image/png`, and `structuredContent` has no
`inline_base64`. Verify by: integration test over HTTP MCP.

AC-4 Error: both `url` and `html` → 400 `invalid_argument` field `html`; neither → field `url`; html over
the cap → field `html` with the cap in the message. Verify by: unit tests in
`crates/brr-core/src/capture/tests.rs`.

AC-5 As an operator, I want MCP to list only agent-useful tools. GIVEN defaults WHEN `tools/list` THEN
none of the §4 tools are listed and their REST routes still answer. Verify by: `parity.rs` NO_MCP_TOOL
list, `tests/it/mcp.rs`, live script `tests/live/73-mcp-tools.sh`.

AC-6 As an operator, I want one picker whose checkmarks match what agents see. GIVEN the builds toolset
off WHEN I open Settings › Agents THEN `build_available` is shown unchecked and the header count
excludes it; toggling a group writes `mcp.default_toolsets`/`mcp.disabled_tools` per §6; saving with a
stale disabled name succeeds. Verify by: `web/tests/e2e/settings.spec.ts` and a browser check.

## 9. Struck

- ~~A new `render_html` tool/endpoint~~: the one-shot ops already own every capture option; a second
  op would duplicate the schema.
- ~~Fetch-domain request interception to serve HTML from a fake origin~~: no fulfil support in the
  drivers today; data URL is engine-neutral.
- ~~`tools/list_changed` notifications~~: HTTP MCP is stateless (no session to notify); the UI says
  agents pick up changes on reconnect.
- ~~Per-connection tool picking (`?tools=`)~~: the user chose the global picker.

## 10. Open questions

- ~~Which surface showed all tools?~~ Old local binary + connected sessions; user chose to improve the
  picker instead (2026-11-23).
- ~~How many tools to cut?~~ "Aggressive" list in §4.
- ~~HTML size cap~~: measured in implementation, recorded in §5.
