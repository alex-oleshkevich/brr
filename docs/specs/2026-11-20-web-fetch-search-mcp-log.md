# Web fetch and search, MCP tool switches, MCP call log

Status: implemented 2026-11-20 (revision 3; see section 13 for what shipped differently). Durable home of the plan; every bead/brief cites a section of this file.

## Request

1. `web_fetch{url}`: open the URL in a throwaway, freshly fingerprinted browser. Try Builds in a configurable order (default fingerprint-chromium → Camoufox → system Chrome), skip ones not installed, escalate to the next when the site blocks (challenge page, main-document 403/429/503, captcha that cannot be solved). Solve captchas through the provider. Use a proxy when one is configured or a healthy one exists. Return the page's main content as a Playwright-style ARIA YAML tree without navigation and page chrome (ads and cookie banners are handled by the Profile's ad blocking and autoconsent), plus URL, title, status, the Build used and every attempt. Size-capped and pageable by cursor. Optionally keep the Tab for further work. PDFs return their text.
2. `web_fetch_many{urls[]}`: the same for up to 10 URLs, bounded parallelism, per-URL results.
3. `web_search{query, engine?, recency?, region?}`: Google, DuckDuckGo or Brave (the model may choose; default from settings) through the same chain; organic results (title, url, snippet).
4. All of them on REST (JSON), CLI and MCP (YAML text).
5. A UI list of every MCP tool, grouped by toolset, with per-tool enable/disable. A disabled tool is not listed and not callable over MCP (HTTP and stdio, including `batch_run` steps).
6. An MCP call log: tool, client, arguments, result, error, duration, time; nothing brr itself keeps secret is ever stored; sizes and row count capped; 7-day retention (configurable); shown in the UI and listed over REST, CLI and MCP.

User decisions (2026-11-20): log policy "full arguments and results minus brr secrets"; log readable from UI, REST, CLI and MCP; `pdf-extract 0.12.1` approved; kept Tabs follow the normal idle flow.

## 1. Code this builds on

| Need | Where |
|---|---|
| Throwaway Instance and cleanup | `crates/brr-daemon/src/services/oneshot/mod.rs:87-122` (`Held`, `Session`; `finish` awaits cleanup `:103-109`, `Drop` only spawns it `:114-120`), `:126-144` `detached`, `:763-784` `launch_instance` (returns the Instance's first Tab), `:808-820` `cleanup` |
| Launch and admission cancellation | `services/instances/mod.rs` `launch` (`LaunchRequest`), first Tab returned `:495`; `services/admission/mod.rs:38` `Cancel = watch::Receiver<Option<EndReason>>`, `:511` `cancelled`; `EndReason::Cancel` |
| Ad blocking / cookie banners / prefs at launch | `services/instances/mod.rs:381-384`; Chromium prefs `brr-engine/src/chromium/mod.rs:179-180`; Profile setting `download_max_mb` (`brr-core/src/model.rs:500`) |
| Downloads | `services/downloads/mod.rs:82` (size cancel), `:179-188` (stored in a task), `:231-239` `quiesce` waits for storing, `:259-266` `DownloadCompleted`; `EventData::Download*(Download)` keyed by `tab_id` (`brr-core/src/event/mod.rs:232-236,414-416`); Artifacts carry `instance_id` |
| Built-in Ephemeral Profile | `services/oneshot/mod.rs:146-185` `ensure_profile` (hard-wired to `oneshot.profile` + `chromium-headless`) |
| Captcha | `services/captcha/mod.rs:183-204` `solve_now`; `policy_of` → `Off` without a key `:272-283`; `on_load` `:221-260`; `solve_now` applies a solution and does not wait for the page `:537`; provider URL is the setting `captcha.provider_url` |
| ARIA snapshot | `brr-engine/src/page/snapshot.rs:16-19`, `:49-60` |
| Network ring (no frame identity, Juggler drops redirect links) | `brr-engine/src/page/network/mod.rs:63-68`, `brr-engine/src/camoufox/network.rs:17-19,65` |
| Engine launch spec | `brr-engine/src/lib.rs:49` `LaunchSpec` (no source, no seed today) |
| Op registry and dispatch | `brr-core/src/registry.rs:20-34`; `brr-daemon/src/app.rs:106-109` `Ctx{app, client}` (7 construction sites); `ops/mod.rs:81-92` `dispatch`, `:147` `output` |
| MCP | `mcp/mod.rs:105-126` (`tool`, `selected`), `:146-171` (client_id path), `:188-227`; stdio forwarder `mcp/forward.rs:46-91` → `http/ops.rs:116-139` |
| Clients | `ops/clients.rs:133-146` (a client may be created with any kind but `connect`) |
| batch | `ops/batch.rs:57` (steps), `:104` `find_mcp`, `:162` `dispatch` |
| Idle | `services/instances/idle/mod.rs:53-127`; `owner.rs:1836-1840` instance reaping checks only the Instance/Profile pin; activity only on Lease-taking calls `services/leases/mod.rs:228-234` |
| Retention | `services/retention/mod.rs:60-68,134-148,150`; `SweepCounts` in `brr-core/src/event/mod.rs` |
| Errors | `brr-core/src/error/mod.rs` (`Timeout{after_ms}` `:83`, `CaptchaBudgetExceeded` `:77`; code/HTTP/exit maps `:272-331`) |
| CLI output sanitizing | `crates/brr/src/cli/format/mod.rs:201` `sanitize` |
| Settings | `brr-core/src/settings/mod.rs:57-84,193,276` |
| Built-in templates | `services/profiles/mod.rs:12-41` |
| UI lists | `web/src/lib/settings/sections/Agents.svelte:23-60`, `web/src/lib/settings/sections.ts`, `web/src/routes/history/+page.svelte:26-30` |

## 2. Outside facts

| Fact | Status |
|---|---|
| Plain HTTP is blocked by all three engines (DDG `html.` 202 duck-grid challenge, Brave 429, Google `enablejs`) | measured 2026-11-20 |
| Use `https://duckduckgo.com/?q=` (JS page) | follows from above |
| fingerprint-chromium accepts `--fingerprint=<u32>` | assumed (upstream README); verified in live test |
| Camoufox fingerprint differs per launch | measured in code |
| Chromium pref `plugins.always_open_pdf_externally=true` and Firefox pref `pdfjs.disabled=true` make PDFs download instead of opening a viewer | assumed; verified by AC-21 on both engines |
| Engine URL params (Google `tbs=qdr:d|w|m|y`, `gl`; DDG `df=d|w|m|y`, `kl` from DDG's region list; Brave `tf=pd|pw|pm|py`, `country`) | assumed; one real URL per engine checked in the live script |
| Live SERPs are not reproducible | measured; live search scripts never gate |

## 3. Now and after

Now: one-shots on CfT headless in the `oneshot` Profile; no escalation, auto proxy or captcha step. MCP filters by toolset only; calls leave only a `tracing` line.

After: toolset `web` (`web.fetch`, `web.fetch_many`, `web.search`); `fetch` Profile and `fingerprint-chromium-headless` template; per-launch fingerprint seed; main-document response tracking in the engine; YAML text for web ops on MCP/CLI; `mcp.disabled_tools`; `Via` on every call; `mcp.tools`; `mcp_call` table, writer, ops, retention, UI.

## 4. Architecture

```mermaid
flowchart LR
  MCPH[MCP HTTP] -->|Ctx.via = Mcp| D[ops::dispatch]
  FWD[brr mcp stdio] -->|header Brr-Via: mcp → Ctx.via = Mcp| D
  REST[REST /v1/*] -->|Ctx.via = Rest| D
  BATCH[batch_run steps] -->|inherits Ctx.via| D
  D -->|via Mcp: disabled? reject| D
  D -->|via Mcp: CallRecord guard| LOG[mcp_log: sanitize, try_send, writer] --> DB[(mcp_call)]
  RET[retention sweep: age] --> DB
  D --> OPS[ops/web.rs]
  OPS --> WEB[services/web: chain, fetch, search, serp, cache, pdf]
  WEB --> INST[instances.launch with on_created + stop]
  WEB --> CAP[captcha::solve_now policy override]
  WEB --> PAGE[page.snapshot_main · page.main_response]
```

Review record:
- 2026-11-20 Grok 4.7 (GrokPlanReview) on revision 1: 11 findings → revision 2.
- 2026-11-20 Codex gpt-6-astra (high) on revision 2: 17 findings → revision 3. Changes: log payload policy chosen by the user (full minus brr secrets) with per-op secret projection instead of a key denylist, batch steps projected inside the parent row, errors of secret ops reduced to code; `Via` transport on `Ctx` instead of `ClientKind`; launch cancellation through `on_created` + stop; first Tab reused, no extra context; `fetch` Profile validated (Ephemeral, captcha off); engine-level main-frame response tracking; `FetchManyItem::Ok{result}`; new `Error::WebFetchFailed`; wait after a captcha solve; PDFs forced to download by prefs, capped by the Profile's `download_max_mb`, Artifacts deleted by instance after stop, one PDF worker; cursor-based paging over immutable cache entries, block-scalar output; chrome hiding limited to page chrome outside sectioning content, restored in `finally`; full-record size bound and row cap in the writer; disabled and cancelled calls logged; Option fields skipped when None; exact JSON/YAML examples; `CaptchaType`/`SolvedBy` reused; proxy names dropped; Build id/version in results; seed in `LaunchSpec`; CLI sanitizes page text.

## 5. Mockups (ASCII until a compiled preview is approved)

```
Settings › Agents
 MCP tools                                         [filter…]
 ▾ web (3/3)                [x] toolset
     [x] web_fetch          Fetch a page as a clean ARIA YAML tree
     [x] web_fetch_many     Fetch up to 10 pages at once
     [x] web_search         Search Google, DuckDuckGo or Brave
 ▾ browser (41/43)          [x] toolset
     [x] navigate …  [ ] evaluate  [ ] upload_file
 Call log   [x] Log MCP calls   Keep [ 7 ] days   At most [ 100000 ] calls

Settings › Web
 Browser order   1 fingerprint_chromium ▲▼ ✓   2 camoufox ▲▼ ✗ Install   3 system ▲▼ ✓
 Proxy           (•) Auto: a healthy proxy if any  ( ) Off  ( ) [proxy or pool ▾]
 [x] Solve captchas   Search engine [DuckDuckGo ▾]  Results [10]
 Timeout [180] s  Per attempt [90] s  Challenge wait [10] s
 Page size [256] KB  Text cap [2048] KB  Cache [600] s

History › Agent calls
 Time      Tool         Client        Duration  Result
 12:04:11  web_fetch    claude-code   4.2 s     ok
 12:03:58  click        claude-code   0.3 s     stale_ref
 [tool ▾] [client ▾] [ok | error | all]                  ‹ 1 2 ›
 row → drawer: arguments, result, error
```

## 6. Flows

### 6.1 web.fetch

1. `cursor` given: look up the cache entry by id. Missing/expired → `InvalidArgument{cursor}` "this page of the result expired; call web_fetch again". Else slice and return; no Tab, no attempts (`attempts: []`). `keep` with `cursor` → `InvalidArgument{keep}`.
2. Validate `url` (same schemes as `CaptureParams`), `timeout`.
3. Resolve and validate the `fetch` Profile (`fetch.profile`): must be Ephemeral and its captcha policy `off`, else `InvalidArgument{fetch.profile}` naming what to change. Created on demand from `fingerprint-chromium-headless` (see 8.6).
4. Resolve the proxy: `proxy` param (proxy id, pool id, or `off`) > `fetch.proxy`. `Auto` = a random healthy proxy, else direct.
5. Deadline `D = now + timeout` (ms; default `fetch.timeout_s`). For each source in `engines` (param, or `fetch.engines` with the browser `services/web/sites.rs` remembers for the host first) while before `D`:
   1. Newest `Installed`/`Registered` Build of that source; for `System` the one whose name contains `chrome` first. None → attempt `skipped{not_installed}`.
   2. Attempt deadline `A = min(D, now + fetch.attempt_timeout_s)`. Everything below runs under `A`, Admission included.
   3. Clone the Profile; set `settings.build = BuildId`, `settings.proxy`, `settings.locale` (param). `launch` with `on_created` (8.7): the Instance id is stored in the attempt's `Session` the moment the Instance row exists, so expiry while queued or starting stops it (`EndReason::Cancel`). The Instance's first Tab is the work Tab (no extra context). Lease to the caller.
   4. Subscribe to events, navigate (`Load`), then wait for network idle up to 3 s (timeout ignored).
   5. Download instead of a page: wait for `DownloadCompleted`/`DownloadCancelled` of this `tab_id` until `A`. Completed and the Artifact starts with `%PDF-` → extract (6.4). Completed and not a PDF → attempt `failed{not_a_page}` and the chain stops with `InvalidArgument{url}` (existing download text). Cancelled for size → stop the chain with `InvalidArgument{url}` "the PDF is larger than the fetch Profile's download_max_mb".
   6. Status: `page.main_response()` (8.5): the latest main-frame navigation response. 403/429/503 → candidate block.
   7. Challenge markers (`serp::CHALLENGE_TITLES`, `serp::CHALLENGE_SELECTORS`): wait up to `fetch.challenge_wait_s` for them to clear; still there → `blocked{challenge}`.
   8. Captcha, if `fetch.solve_captcha`: `solve_now(app, call, false, Some(CaptchaPolicy::OnDemand))`. `Ok(None)` → none. `Ok(Some)` → wait for a main-frame navigation or the captcha frame to disappear, up to `fetch.challenge_wait_s`, then step 6 once more. `CaptchaFailed` or `Conflict{captcha_in_progress}` → `blocked{captcha}`; `CaptchaBudgetExceeded` → `blocked{captcha_budget}`. `fetch.solve_captcha` false and a captcha present → `blocked{captcha}`.
   9. Status 403/429/503 still → `blocked{http_403|http_429|http_503}`.
   10. Blocked or failed → record the attempt, `session.finish().await?` (a stop failure ends the chain with that error: no next launch while a browser may still run), next source.
   11. Page → `page.snapshot_main(mode)`; cap at `fetch.max_text_kb` (`text_truncated: true`); store in the cache (6.3); first page.
   12. `keep` → the Session is disarmed only after every fallible step above succeeded; return `instance_id`, `tab_id`. Else `finish()`.
6. Attempt errors that are not blocks (`launch_error`, `queue_timeout`, engine error, `pdf_unreadable`) → `failed{code}`; finish; next source.
7. After the loop (8.3 `Error::WebFetchFailed`):
   - every attempt skipped → `NotFound{what: "an installed browser for web fetch"}` with message "install one: brr build install --source fingerprint_chromium".
   - `D` passed → `WebFetchFailed{timed_out: true, attempts}`.
   - otherwise → `WebFetchFailed{timed_out: false, attempts}`; message "blocked on every browser" when any attempt was blocked, else the last failure's message.
8. Caller drops the future → every Session cleans up in `Drop`; an Instance still queued is stopped through its id from `on_created`.

### 6.2 web.fetch_many and web.search

- fetch_many: `stream::iter(urls).map(fetch).buffered(concurrency)`; `keep` refused; each error becomes `FetchManyItem::Error`.
- search: the chain of 6.1 on `serp::url(engine, query, recency, region, locale)`. Instead of step 11, `serp::extract(engine)` runs through `page.evaluate`: organic results only, ads dropped, `/url?q=` and `uddg=` unwrapped, cut to `limit`. No results and no "no results" marker → `blocked{no_results_markup}`. Search never keeps the Tab or uses the cache.

### 6.3 Cache and cursor

- `services/web/cache.rs`: `Mutex<VecDeque<Entry{id: String, at: Instant, bytes: usize, result: Arc<FetchResult>}>>`. `id` = 16 random bytes hex. Entry `bytes` = text + url + title + attempts JSON length. At most `CACHE_MAX_ENTRIES = 32` and `CACHE_MAX_BYTES = 32 MiB`; oldest out first; TTL `fetch.cache_ttl_s` checked on access (no timer). Entries are immutable.
- Paging: pages are text fragments of the full YAML (or PDF text), not standalone YAML. A page ends at the last `\n` within `fetch.page_kb`; a single line longer than a page is cut at the last UTF-8 char boundary within the limit. `next_cursor = "<id>:<byte offset>"`; absent on the last page. A result that fits one page is not cached.

### 6.4 PDF

- The `fetch` Profile has prefs `plugins.always_open_pdf_externally: true` (Chromium) and `pdfjs.disabled: true` (Camoufox), so PDFs always download; `download_max_mb: 20` caps them inside the download service.
- Extraction: `pdf_extract::extract_text_from_mem` inside `spawn_blocking`, holding a permit of a global `Semaphore(1)` that moves into the closure (at most one extraction runs, even after a timed-out caller). Panics → `JoinError` → `failed{pdf_unreadable}`. Text capped at `fetch.max_text_kb` after extraction. A caller past `A` gets the timeout; the running extraction finishes and is discarded.
- Ownership: after the attempt's `finish()` (Instance stopped, downloads quiesced), every Artifact of kind Download with that `instance_id` is deleted. This covers late completions, non-PDFs and failures.

### 6.5 Kept Tab lifetime (normal idle flow)

- The Instance is an ordinary Managed Instance of the `fetch` Profile with one Tab, not in the oneshot Pool.
- Idle counts from the last Lease-taking call; read-only tools (`snapshot`, `get_text`, `screenshot`, …) do not count, as for every Tab.
- After `idle.tab_min` (15) the only Tab is blanked (no Reaping state, no grace) and stays listed. After `idle.instance_min` (30) the Instance goes Reaping, then stops after `idle.grace_s` (60) with `end_reason: reaped`; the Ephemeral data dir is deleted. Memory pressure may reap earlier.
- `tab_pin` protects the Tab from blanking but not the Instance from reaping (instance reaping reads only the Instance/Profile pin, `owner.rs:1836-1840`; the requirements' wording of pins is broader than this, recorded here, not changed). Longer life: the `fetch` Profile's `idle` overrides.

### 6.6 MCP calls

1. Every entry sets `Ctx.via`: MCP HTTP → `Mcp`; `/v1/ops/{name}` and REST routes → `Rest`, unless the request carries header `Brr-Via: mcp` (sent by the stdio forwarder) → `Mcp`; the UI's REST client stays `Rest`; batch steps inherit the batch's `via`. Under ADR 0002 the header is trusted like every other request.
2. `dispatch` with `via == Mcp`: create a `CallRecord` guard (tool, client, started, sanitized args). If `op.spec.mcp_tool` is in `mcp.disabled_tools` → `InvalidArgument{field:"tool"}` "tool X is disabled in Settings › Agents" — recorded like any error. Run the handler; on return the guard records ok/result or error. Guard dropped without an outcome (caller gone) → recorded with `error_code: "cancelled"`.
3. Recording (`mcp.log_calls` true): sanitize (8.4) in the caller's task, build the complete row, bound it (8.4), `try_send` into a channel of `LOG_QUEUE = 64`; full → dropped, counted in `brr_mcp_log_dropped_total`. One writer task inserts and, every 100 inserts, deletes rows beyond `mcp.log_max_rows` (oldest first) in the same transaction. Writer errors are logged with `warn!`, never retried.
4. `tools/list`: local reads `app.settings()`; stdio calls `mcp.tools` once per list. Web ops advertise no output schema and return one text block (8.2).

## 7. Acceptance criteria

```
AC-1  As an agent, I want clean page content. GIVEN a local fixture page (site nav, article with its own <header><h1>, aside inside article, footer)
      WHEN web_fetch THEN status 200, engine fingerprint_chromium, the snapshot has the article h1 and the in-article aside, and no site nav/footer;
      the DOM afterwards equals the DOM before (outerHTML compare). Verify: integration test (BRR_TEST_CHROME), fixture served by axum.
AC-2  Escalation. GIVEN a fixture that answers 403 to Chromium user agents WHEN web_fetch THEN engine camoufox and
      attempts [{engine: fingerprint_chromium, result: {outcome: blocked, reason: http_403}}, {engine: camoufox, result: {outcome: ok}}];
      the first Instance has ended before the second was created (event order). Verify: integration (BRR_TEST_CHROME + BRR_TEST_CAMOUFOX).
AC-3  GIVEN no Build for any source THEN NotFound with "brr build install --source fingerprint_chromium", nothing launched. Verify: unit (source resolution).
AC-4  GIVEN every engine blocked THEN WebFetchFailed{timed_out:false} with all attempts, no Instance running.
      GIVEN timeout 5000 and a page that never loads THEN WebFetchFailed{timed_out:true} within 5 s + stop time, no Instance running. Verify: integration.
AC-5  Cancellation. GIVEN limits.max_instances reached and attempt_timeout shorter than admission.queue_timeout WHEN web_fetch
      THEN the attempt ends, its queued Instance ends with end_reason cancel, and after capacity frees no Instance of that attempt ever starts.
      GIVEN the caller drops mid-attempt THEN the same. Verify: integration with a fake-capacity setup.
AC-6  Proxy. fetch.proxy auto + one healthy proxy → the Instance's proxy_id is it, result.proxy "host:port"; none healthy → direct, no proxy key.
      Verify: unit (resolution) + live script (instance.get).
AC-7  Captcha. GIVEN captcha.provider_url pointing at a local mock 2captcha and a stored key THEN solved → captcha {captcha_type, solved_by: provider}
      and the status is re-read after the wait; mock failure → attempt blocked captcha and the chain continues; no key → blocked captcha;
      solve_captcha false → blocked captcha without calling the mock; budget exhausted → blocked captcha_budget. Verify: integration with the mock.
AC-8  Challenge. GIVEN a fixture whose challenge marker clears after 2 s THEN ok; one that never clears THEN blocked challenge after challenge_wait_s.
      Verify: integration.
AC-9  Status. GIVEN redirect 302→200, a 403 iframe in a 200 page, a URL with #fragment, and a 403 page that reloads into 200 after a challenge
      THEN main_response reports 200 in each, on both engines. Verify: brr-engine integration tests (BRR_TEST_CHROME, BRR_TEST_CAMOUFOX).
AC-10 Paging. GIVEN a 600 KB snapshot THEN page 1 is ≤ page_kb ending at a newline, next_cursor set; following cursors returns the rest without launching;
      a line longer than page_kb is split on a char boundary; multibyte text never splits a char; an expired or unknown cursor → InvalidArgument{cursor};
      33 entries evict the oldest; byte cap evicts by bytes. Verify: unit tests (cache with injected Instant) + one integration test counting Instances.
AC-11 Keep. GIVEN keep:true THEN tab_id/instance_id set, the Instance has exactly one Tab, snapshot{tab_id} shows the page with its nav;
      keep with cursor → InvalidArgument{keep}. Verify: integration.
AC-12 Kept lifetime. GIVEN the fetch Profile idle overrides tab_min 1, instance_min 2, grace_s 5 THEN after ~1 min the Tab is blank and listed,
      after ~2 min + grace the Instance ends reaped and its data dir is gone; a navigate at 30 s moves the blanking. Verify: next_due/tab_reap unit tests for
      a one-Tab Instance + tests/live/web_fetch_keep.sh (real waits, live only).
AC-13 Search. GIVEN saved SERP fixtures per engine THEN organic results only, unwrapped URLs, no ads; URL builder emits tbs=qdr:w&gl=de / df=w&kl=de-de /
      tf=pw&country=de for recency week, region de. Verify: unit tests on fixtures (tests/fixtures/serp/*.html); tests/live/web_search.sh non-gating.
AC-14 fetch_many. 3 URLs, one unreachable → 3 items in order, the bad one {status: error}; keep → InvalidArgument{keep}; never more than `concurrency`
      Instances of it at once. Verify: integration.
AC-15 PDF. Attachment PDF and inline PDF (Content-Type application/pdf, no disposition) → content_type pdf with its text on both engines; non-PDF download
      → InvalidArgument{url}; PDF over 20 MB → InvalidArgument naming download_max_mb; corrupt PDF → failed pdf_unreadable, daemon alive;
      no Download Artifact of the Instance remains in any case. Verify: integration with fixtures.
AC-16 Profile guard. fetch Profile changed to captcha auto or Persistent → InvalidArgument{fetch.profile}. Verify: unit.
AC-17 Disabled tools. evaluate disabled → absent from tools/list over HTTP and brr mcp; calls over either and as a batch step → error "tool evaluate is
      disabled in Settings › Agents", and a log row with ok false; the same call over REST works and writes no row. Unknown name in
      settings set mcp.disabled_tools → InvalidArgument{mcp.disabled_tools}. Verify: daemon tests (local MCP + REST) + tests/live/mcp_tools.sh (stdio).
AC-18 Log. An MCP navigate → one row (tool, client, args, result, ok, duration_ms); a batch of 2 → 3 rows (batch + steps); a dropped call → error_code
      cancelled; log_calls false → none. Verify: integration.
AC-19 No brr secret stored. MCP calls credential_create (password, totp, notes), credential_update, credential_import (file), bitwarden_connect,
      captcha_settings_set (api_key), storage_backend_set/test (secret_access_key), settings_set {"backup.passphrase"}, proxy_create/update (password),
      proxy_import (text), profile_cookies_import (data), profile_cookies_export (result), cookies_set (values), cookies_get (result), upload_file
      (files[].data), extension_add (file), profile_export/import (archive), backup_create/restore (passphrase), navigate to https://u:p@host/
      and the same calls inside batch_run, each with a unique marker value, plus each failing with invalid input
      THEN no marker appears anywhere in mcp_call (SELECT over all columns). Verify: integration test.
AC-20 Bounds. A 5 MB inline screenshot result → stored as {omitted: "artifact data", bytes: N}; every row's args, result and error_message each ≤ log_max_kb
      after JSON encoding; 150 rows with log_max_rows 100 → 100 rows after the writer's trim; age sweep deletes rows older than mcp_calls_days and
      retention.sweep_completed counts mcp_calls. Verify: unit (sanitize/bound) + store tests + retention tests (sweep_at).
AC-21 Output shapes. REST web.fetch returns the JSON of section 8.2; MCP returns one text block equal to the YAML example and lists no output schema;
      `brr web fetch` prints the YAML with control sequences removed; `--json` prints the JSON. Verify: unit tests of render + CLI test + MCP test.
AC-22 UI. Agents lists tools by toolset including web; toggles persist via settings.set; Web section edits fetch.* and search.*; History › Agent calls
      lists, filters by tool/client/ok and opens a call. Verify: Playwright e2e in web/ with axe.
```

## 8. Types, formats, config

### 8.1 brr-core types (`crates/brr-core/src/web.rs`, `model.rs`)

```rust
// model.rs
enums! { Toolset { Browser, Instances, Profiles, Builds, Network, Credentials, Captcha, Storage, System, Web } } // ALL: [Toolset; 10]

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Via { Rest, Mcp }

// web.rs
#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SearchEngine { Google, Duckduckgo, Brave }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "snake_case")]
pub enum ContentMode { #[default] Main, Full }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ContentType { Page, Pdf }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Recency { Day, Week, Month, Year }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum FetchProxy { Off, Auto, ProxyId(ProxyId), PoolId(PoolId) }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum BlockReason { Http403, Http429, Http503, Challenge, Captcha, CaptchaBudget, NoResultsMarkup }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(rename_all = "snake_case", tag = "outcome")]
pub enum AttemptOutcome { Ok, Skipped { reason: String }, Blocked { reason: BlockReason }, Failed { code: String, message: String } }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct Attempt { pub engine: BuildSource, pub result: AttemptOutcome, pub ms: u64 }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct CaptchaOutcome { pub captcha_type: CaptchaType, pub solved_by: SolvedBy } // existing types

#[derive(Deserialize, JsonSchema, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct FetchParams {
    pub url: String,
    pub mode: Option<ContentMode>,
    pub engines: Option<Vec<BuildSource>>,
    pub proxy: Option<String>,       // proxy id, pool id, or "off"
    pub locale: Option<String>,
    pub timeout: Option<u64>,        // ms, whole chain
    pub cursor: Option<String>,      // from next_cursor
    pub keep: Option<bool>,
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FetchResult {
    pub url: String,
    pub final_url: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub status: Option<u16>,
    pub title: String,
    pub content_type: ContentType,
    pub engine: BuildSource,
    pub build_id: BuildId,
    pub build_version: String,
    #[serde(skip_serializing_if = "Option::is_none")] pub proxy: Option<String>,   // host:port only
    #[serde(skip_serializing_if = "Option::is_none")] pub captcha: Option<CaptchaOutcome>,
    pub attempts: Vec<Attempt>,
    pub text: String,                 // this page of the YAML (page) or plain text (pdf)
    pub total_bytes: u32,
    pub text_truncated: bool,         // the whole text hit fetch.max_text_kb
    #[serde(skip_serializing_if = "Option::is_none")] pub next_cursor: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")] pub instance_id: Option<InstanceId>,
    #[serde(skip_serializing_if = "Option::is_none")] pub tab_id: Option<TabId>,
}

#[derive(Deserialize, JsonSchema, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct FetchManyParams {
    pub urls: Vec<String>,            // 1..=MAX_FETCH_MANY (10)
    pub concurrency: Option<u8>,      // 1..=MAX_FETCH_CONCURRENCY (4), default 3
    pub mode: Option<ContentMode>,
    pub engines: Option<Vec<BuildSource>>,
    pub proxy: Option<String>,
    pub locale: Option<String>,
    pub timeout: Option<u64>,         // ms per URL
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
#[serde(rename_all = "snake_case", tag = "status")]
pub enum FetchManyItem { Ok { result: FetchResult }, Error { url: String, code: String, message: String } }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct FetchManyResult { pub results: Vec<FetchManyItem> }

#[derive(Deserialize, JsonSchema, Debug, Clone)]
#[serde(deny_unknown_fields)]
pub struct SearchParams {
    pub query: String,
    pub engine: Option<SearchEngine>,
    pub limit: Option<u32>,           // 1..=MAX_SEARCH_LIMIT (30)
    pub recency: Option<Recency>,
    pub region: Option<String>,       // ISO 3166 alpha-2, lowercase
    pub locale: Option<String>,
    pub proxy: Option<String>,
    pub engines: Option<Vec<BuildSource>>,
    pub timeout: Option<u64>,         // ms
}

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SearchHit { pub title: String, pub url: String, pub snippet: String }

#[derive(Serialize, Deserialize, JsonSchema, Debug, Clone, PartialEq)]
pub struct SearchResult {
    pub query: String,
    pub engine: SearchEngine,
    pub browser: BuildSource,
    #[serde(skip_serializing_if = "Option::is_none")] pub proxy: Option<String>,
    pub attempts: Vec<Attempt>,
    pub results: Vec<SearchHit>,
}

pub fn text_render(op: &str) -> Option<fn(&serde_json::Value) -> Result<String, Error>>;
// Some for "web.fetch", "web.fetch_many", "web.search"; None otherwise.
```

### 8.2 Output formats (exact)

REST/`--json` is the serde JSON of the result types. MCP and the CLI print YAML built by hand: every scalar string is JSON-quoted (`serde_json::to_string`), numbers/bools/enums plain, lists as `- `; `text` is always a block scalar `|` indented 2 spaces (key `snapshot` for `content_type: page`, `text` for `pdf`), so page fragments are valid YAML whatever they contain.

web.fetch, page, first of two pages:
```yaml
url: "https://example.com/a"
final_url: "https://example.com/a"
status: 200
title: "Example"
content_type: page
engine: fingerprint_chromium
build: "fingerprint_chromium 142.0.7444.175 (01K…)"
proxy: "203.0.113.5:8080"
attempts:
  - engine: fingerprint_chromium
    outcome: ok
    ms: 2310
total_bytes: 412345
next_cursor: "9f2c…:262140"
snapshot: |
  - heading "Example" [level=1]
  - paragraph: "…"
```
PDF: `content_type: pdf` and `text: |`. Kept: adds `instance_id`, `tab_id`. Blocked attempts render `outcome: blocked` + `reason: http_403`; failed `outcome: failed` + `code` + `message`.

web.fetch_many: one document per item separated by `---`; an error item is `status: error`, `url`, `code`, `message`; an ok item is `status: ok` followed by the web.fetch document.

web.search:
```yaml
query: "tokio select"
engine: duckduckgo
browser: camoufox
results:
  - title: "tokio::select - Rust"
    url: "https://docs.rs/tokio/latest/tokio/macro.select.html"
    snippet: "Waits on multiple concurrent branches…"
```

Terminal failure (`WebFetchFailed`), JSON `details`: `{"timed_out": false, "attempts": [...]}`; MCP error text is the existing `code: message\n<json body>`.

### 8.3 Errors (`brr-core/src/error/mod.rs`)

```rust
WebFetchFailed { timed_out: bool, attempts: Vec<Attempt> },
// code "WebFetchFailed", HTTP 502, next free exit code; message: "blocked on every browser" or the last failure's message,
// plus " (timed out)" when timed_out; details carry timed_out and attempts.
```

### 8.4 Call log sanitizing and bounds (`crates/brr-daemon/src/services/mcp_log/`)

Policy (user decision): store full args and results except what brr itself keeps secret. Applied by op name, then to URLs everywhere; batch steps are sanitized with their own op's rule, both in their own rows and inside the batch row's `steps[].args`/results.

| Op | Args stored | Result stored | error_message |
|---|---|---|---|
| `credential.create`, `credential.update` | fields `password`, `totp`, `notes` → `"[secret]"` | as is (never holds secrets) | omitted |
| `credential.import` | `file` → `{omitted: "secret", bytes}` | as is | omitted |
| `bitwarden.connect` | every field → `"[secret]"` except `server_url` | as is | omitted |
| `captcha.settings_set` | `api_key` → `"[secret]"` | as is | omitted |
| `storage.backend_set`, `storage.backend_test` | `secret_access_key` → `"[secret]"` | as is | omitted |
| `settings.set` | value of keys in `SECRET_SETTINGS` (`backup.passphrase`) → `"[secret]"` | same rule on the echoed settings | omitted |
| `proxy.create`, `proxy.update` | `password` → `"[secret]"` | as is | omitted |
| `proxy.import` | `text` → `{omitted: "secret", bytes}` | as is | omitted |
| `profile.cookies_import` | `data` → omitted with bytes | as is | omitted |
| `profile.cookies_export` | as is | `data` → omitted with bytes | kept |
| `tab.cookies_set` | each cookie `value` → `"[secret]"` | as is | omitted |
| `tab.cookies_get` | as is | each cookie `value` → `"[secret]"` | kept |
| `tab.upload_file` | `files[].data` → omitted with bytes | as is | kept |
| `extension.add` | `file` → omitted with bytes | as is | kept |
| `profile.export`, `profile.import`, `backup.create`, `backup.restore` | `passphrase` → `"[secret]"`, archive/data → omitted with bytes | archive/data → omitted with bytes | omitted |
| `artifact.fetch`, any op returning a `Delivery` | as is | inline `data` → `{omitted: "artifact data", bytes}`; signed `url` kept (expires) | kept |
| `mcp_call.list`, `mcp_call.get` | as is | `{omitted: "log entries", count}` | kept |
| every other op | as is | as is | kept |

Then on every string in args and result: URL userinfo `scheme://user:pass@` → `scheme://[secret]@`.

Bounds: args, result and error_message are each JSON-encoded and must be ≤ `mcp.log_max_kb` after encoding; one over the bound is replaced by `{"truncated": true, "bytes": <encoded length>, "head": "<prefix>"}` with the prefix cut on a UTF-8 boundary so the encoded replacement fits. Queue bound: `LOG_QUEUE = 64` rows × 3 × `log_max_kb`. Row cap enforced by the writer (6.6).

### 8.5 Engine (`crates/brr-engine`)

```rust
// lib.rs LaunchSpec gains
pub fingerprint_seed: Option<u32>,   // Chromium driver adds `--fingerprint=<seed>` when Some
// page: latest main-frame navigation response, reset on each main-frame navigation commit
pub struct MainResponse { pub url: String, pub status: u16, pub mime: String }
impl Page {
    pub fn main_response(&self) -> Option<MainResponse>;
    pub async fn snapshot_main(&self, mode: ContentMode) -> Result<String, Error>;
}
```
- `main_response`: Chromium from `Network.responseReceived` with `type == Document` and `frameId == main frame id` (the last one for the current loader, so redirects end at the final hop and a later reload replaces it); Camoufox from the Juggler response event of the main frame's navigation request. Kept on the page's network state.
- `snapshot_main(Main)`: root = `main`, else `[role=main]`, else the `article` with the most text, else `body`. Hide (set `hidden`, remember old value) `nav`, `[role=navigation]`, `[role=banner]`, `[role=contentinfo]`, `[role=complementary]`, `[aria-hidden=true]` inside the root, and `header`, `footer`, `aside`, `dialog` only when they are not inside `article`, `main`, `section` or `[role=main]`. Snapshot without refs; restore every attribute in `finally`. `Full` = the plain snapshot of `body`, untouched.

### 8.6 Settings (`brr-core/src/settings/mod.rs`)

```rust
pub struct McpSettings {
    pub default_toolsets: Vec<Toolset>,
    pub disabled_tools: Vec<String>,  // []
    pub log_calls: bool,              // true
    pub log_max_kb: u32,              // 64, 1..=1024
    pub log_max_rows: u32,            // 100_000, 1_000..=10_000_000
}
pub struct FetchSettings {            // section `fetch`
    pub profile: String,              // "fetch"
    pub engines: Vec<BuildSource>,    // [FingerprintChromium, Camoufox, System], non-empty
    pub proxy: FetchProxy,            // Auto
    pub solve_captcha: bool,          // true
    pub timeout_s: u64,               // 180, 5..=600 (revised from 90, see 13)
    pub attempt_timeout_s: u64,       // 90, 5..=600 (revised from 40, see 13)
    pub challenge_wait_s: u64,        // 10, 0..=60
    pub page_kb: u32,                 // 256, 16..=4096
    pub max_text_kb: u32,             // 2048, page_kb..=16384
    pub cache_ttl_s: u64,             // 600, 0..=86400
}
pub struct SearchSettings {           // section `search`
    pub engine: SearchEngine,         // Duckduckgo
    pub limit: u32,                   // 10, 1..=30
}
pub struct RetentionSettings { /* … */ pub mcp_calls_days: u32 /* 7, 1..=365 */ }
```
`SweepCounts` gains `mcp_calls: u32`; `SweepRule` gains `McpCallsAge`.

Built-ins (`services/profiles/mod.rs`, `services/oneshot/mod.rs`):
- template `fingerprint-chromium-headless` (FingerprintChromium, `stable`, Headless).
- `ensure_profile(store, name, template, adjust)` generalized; the `fetch` Profile: Ephemeral, captcha `off`, `block_ads: true`, `dismiss_cookies: true`, `download_max_mb: Some(20)`, prefs `plugins.always_open_pdf_externally: true`, `pdfjs.disabled: true`.

### 8.7 Daemon seams

```rust
// services/instances: LaunchRequest gains
pub on_created: Option<tokio::sync::oneshot::Sender<InstanceId>>, // sent once the Instance row exists, before Admission waits
// services/captcha
pub async fn solve_now(app: &Arc<App>, call: &TabCall, human_fallback: bool, policy: Option<CaptchaPolicy>)
    -> Result<Option<(Detected, SolvedBy)>, Error>; // `policy` replaces the Profile's policy when a key is stored; without a key the result is as today
// app.rs
pub struct Ctx { pub app: Arc<App>, pub client: CallClient, pub via: Via }
// http: header `Brr-Via: mcp` (const VIA_HEADER) sets via = Mcp
```

### 8.8 Storage

```sql
-- crates/brr-store/src/migrations/0010_mcp_calls.sql
CREATE TABLE mcp_call (id TEXT PRIMARY KEY, ts INTEGER NOT NULL, client_id TEXT NOT NULL,
  client_label TEXT NOT NULL, tool TEXT NOT NULL, args TEXT NOT NULL, ok INTEGER NOT NULL,
  error_code TEXT, error_message TEXT, result TEXT, duration_ms INTEGER NOT NULL);
CREATE INDEX mcp_call_ts ON mcp_call (ts);
CREATE INDEX mcp_call_tool_ts ON mcp_call (tool, ts);
```
```rust
// brr-core model.rs
pub struct McpCall { pub id: McpCallId, pub ts: i64, pub client_id: ClientId, pub client_label: String, pub tool: String,
  pub args: serde_json::Value, pub ok: bool, pub error_code: Option<String>, pub error_message: Option<String>,
  pub result: Option<serde_json::Value>, pub duration_ms: u64 }
pub struct McpCallSummary { pub id: McpCallId, pub ts: i64, pub client_id: ClientId, pub client_label: String, pub tool: String,
  pub ok: bool, pub error_code: Option<String>, pub duration_ms: u64 }
pub struct McpToolInfo { pub name: String, pub op: String, pub toolset: Toolset, pub summary: String, pub read_only: bool, pub enabled: bool }
// brr-store/src/mcp_call.rs
pub fn insert(c: &Connection, call: &McpCall) -> Result<(), Error>;
pub fn trim(c: &Connection, max_rows: u32) -> Result<u32, Error>;          // deletes oldest beyond max_rows
pub fn list(c: &Connection, filter: &McpCallFilter, limit: u32, cursor: Option<&str>) -> Result<Page<McpCallSummary>, Error>;
pub fn get(c: &Connection, id: &McpCallId) -> Result<McpCall, Error>;
pub fn count_before(c: &Connection, cutoff: i64) -> Result<u32, Error>;
pub fn delete_before(c: &Connection, cutoff: i64) -> Result<u32, Error>;
pub struct McpCallFilter { pub tool: Option<String>, pub client_id: Option<ClientId>, pub ok: Option<bool>, pub since: Option<i64>, pub until: Option<i64> }
```

### 8.9 Operations

| op | REST | MCP | CLI | toolset |
|---|---|---|---|---|
| `web.fetch` | `POST /v1/web/fetch` | `web_fetch` | `brr web fetch <url>` | web |
| `web.fetch_many` | `POST /v1/web/fetch-many` | `web_fetch_many` | `brr web fetch-many <urls...>` | web |
| `web.search` | `POST /v1/web/search` | `web_search` | `brr web search <query>` | web |
| `mcp.tools` | `GET /v1/mcp/tools` | `mcp_tools` | `brr mcp-tools` | system |
| `mcp_call.list` | `GET /v1/mcp/calls?tool&client_id&ok&since&until&limit&cursor` | `mcp_call_list` | `brr mcp-call list` | system |
| `mcp_call.get` | `GET /v1/mcp/calls/{id}` | `mcp_call_get` | `brr mcp-call get <id>` | system |

`settings.set` validates `mcp.disabled_tools` against the registry. New crate `pdf-extract = "0.12.1"` in the workspace and AGENTS.md's approved list (user approval 2026-11-20).

## 9. How the pieces connect

- Entries build `Ctx{via}` (6.6); `dispatch` gates, records through `mcp_log::CallRecord`, and runs the handler. `McpServer::tool` skips the output schema and `call_tool` returns `ContentBlock::text(render(&value))` when `brr_core::web::text_render(op.spec.name)` is `Some`; the CLI prints the same through `cli::format` sanitizing.
- `ops/web.rs` → `services::web::{fetch, fetch_many, search}`. `services/web/chain.rs` owns 6.1 step 5 and takes a closure for "what to read from the page" (snapshot or SERP extraction); `fetch.rs` adds cursor/cache/keep/PDF; `search.rs` adds the SERP URL and extraction; `serp.rs` holds URL builders, challenge markers, extractor JS and the DDG region list; `pdf.rs` the extractor and semaphore; `cache.rs` 6.3.
- The chain launches through `instances.launch(LaunchRequest{on_created, ..})`, keeps ids in a oneshot `Session`, reads `page.main_response()`, settles captchas with `solve_now(.., Some(OnDemand))`, deletes the Instance's Download Artifacts after stop.
- `mcp_log` writer inserts through `brr_store::mcp_call`, trims to `log_max_rows`; `retention::plan_with` adds `McpCallsAge` from `count_before`/`delete_before`; `SweepCounts.mcp_calls` carries the count.
- UI: `Agents.svelte` reads `GET /v1/mcp/tools`; `web/src/lib/settings/sections/Web.svelte` registered in `sections.ts`; `history/+page.svelte` gets an `agent-calls` tab backed by `mcp_call.list`/`get`; `web/src/lib/api/schema.d.ts` regenerated.

## 10. Rejected

Plain HTTP before the browser (measured blocked); search engine APIs (keys); the oneshot pool for fetch (defeats rotation); auto-installing browsers; human captcha fallback in fetch; markdown mode (`oneshot_markdown`); GET forms of `/v1/web/*`; pushing `tools/list_changed` (stateless HTTP MCP); disabling tools for REST/CLI; a YAML crate; a new `OperationSpec` field (126 literals for three ops); JSON instead of YAML on MCP (user asked YAML); single-flight cache misses; caching repeated identical requests (cursor only); counting read-only calls as activity; crawling, schema extraction, news/image search; proxy names in `proxy` (ids only); metadata-only logging (user chose full minus brr secrets); masking typed text (same decision).

## 11. Open questions

All resolved: proxy auto; System Chrome named `chrome` first; escalate within one deadline; REST JSON / MCP+CLI YAML; DuckDuckGo default; log = every call with `via == Mcp`, batch steps included; 7 days + 100 000 rows; kept Tabs follow the normal idle flow; log readable from UI, REST, CLI and MCP.

## 12. Implementation waves

1. brr-core (8.1–8.3, 8.6 settings, `McpCall*`, `Via`, render), brr-store (8.8), brr-engine (8.5), workspace dependency + AGENTS.md.
2. brr-daemon: (a) `services/web` + `ops/web.rs` + built-ins; (b) instances `on_created`, captcha override; (c) `Via`, dispatch gate, MCP text output, forwarder header, `mcp.tools`, settings validation; (d) `mcp_log` + `mcp_call` ops + retention.
3. brr CLI printing; web UI; API schema regeneration.
4. Live scripts `tests/live/web_fetch.sh`, `web_fetch_keep.sh`, `web_search.sh` (non-gating), `mcp_tools.sh`, `mcp_log.sh`; `just verify`.

## 13. Reconciliation (shipped vs plan, 2026-11-20)

Every difference between this plan and the shipped code, with its reason. Anything not listed shipped as written.

- 8.1 `FetchManyItem::Ok { result: Box<FetchResult> }`: clippy `large_enum_variant`. `text_render` returns `Option<TextRender>` (`type TextRender = fn(&Value) -> Result<String, Error>`). Core has its own `web::SolvedBy { Provider, Human }`; the daemon's lives in `services/captcha`. `BlockReason::Http403/429/503` carry explicit renames `http_403|http_429|http_503` (snake_case alone gives `http403`). The YAML always prints `text_truncated` and prints `attempts: []` when empty.
- 8.5 `main_response` is cleared when a new main-frame document request starts, not at commit: on Juggler the response can arrive after the commit. A navigation with no network request (`about:blank`, `data:`, bfcache) keeps the previous value.
- 8.7 `ensure_profile(store, name, template, adjust)` shipped as `oneshot::ensure_builtin_profile`; `ensure_profile` keeps its old signature and calls it.
- 6.1 step 3 and 9: the chain uses its own attempt guard in `services/web/chain.rs` (stop with `Cancel` if never ready, else `Stop`, then delete the Instance's Download Artifacts) instead of the pool-aware oneshot `Session`. The page reader is an enum (`Reader::{Page, Serp}`), not a closure, so the op futures stay `Send`.
- 6.1: `timeout` is validated as 1..=600 000 ms and an empty `engines` list is rejected, inside the chain. A non-PDF download stops the chain with `InvalidArgument{url}`, so no `not_a_page` attempt is ever visible. Failed attempts carry `Error::code()` (e.g. `Timeout`, `NavigationFailed`) or the fixed codes `pdf_unreadable`, `download_cancelled`. `NotFound.what` carries the install hint. The newest Build is chosen by version (`compare_versions`), as the builds service does. The fetch Profile's captcha must be exactly `Some(Off)`. The challenge wait polls every 250 ms.
- 6.4: `Web.pdf` is `Arc<Semaphore>` so the permit can be owned by the blocking task.
- 6.6: the writer trims at start and every 100 inserts (no transaction around insert + trim; `Store::run` opens none). `mcp.log_max_rows` minimum is 1 000.
- 8.4: the inline Delivery field is `inline_base64` (replaced by `{omitted: "artifact data", bytes}`), not `data`. `backup.create` has no passphrase argument; the rule still redacts one if present.
- 8.9: `mcp.tools` returns `{ tools: [...] }` and `mcp_call.list` returns `{ calls, next_cursor }` (MCP output schemas must be objects; repo list ops name their collection). `keep` on `web.fetch_many` is rejected in the handler so the error names the field.
- 6.6 step 4: `brr mcp` listing calls `mcp.tools` without the `brr-via` header, so listing is not logged.
- `services::web::serp` is `pub` with `pub fn` helpers so the browser it-test can evaluate the extractors; the expected results are duplicated in `tests/it/web.rs` (`ORGANIC`).
- Live scripts are `tests/live/70-web-fetch.sh`, `71-web-fetch-keep.sh`, `72-web-search.sh` (needs `BRR_LIVE_NETWORK=1`, never fails on a block), `73-mcp-tools.sh`, `74-mcp-log.sh`.
- Not covered by a test: AC-7's spent-budget case (`blocked{captcha_budget}`).
- Live test 2026-11-20 (real 2captcha, aresa's proxy, real fingerprint-chromium 150 and Camoufox 158):
  - `fetch.timeout_s` 90 → 180 and `fetch.attempt_timeout_s` 40 → 90: a provider solve alone took 20–40 s, so a reCAPTCHA on reddit.com was solved but the attempt timed out before the page was read.
  - The challenge check now runs around the captcha step (wait, solve, wait again) instead of before it: Google `/sorry/` and Cloudflare challenge pages are captchas.
  - A challenge that needs a click (Brave's proof-of-work "Verify") gets one click from `serp::CHALLENGE_CLICKS` before the second wait.
  - Google result links are opaque `/goto?url=<token>` redirects; `search` resolves them with one request each (302 `Location`), keeping the goto URL on failure.
- Second live round (Reddit): attempts navigate with `WaitUntil::Domcontentloaded` (Reddit's JS check never fires `load` within the attempt), and the captcha step solves only with block evidence: the challenge did not clear, or the status was 403/429/503. A harmless captcha widget on a readable page is left alone (`harmless_captcha_widget_is_not_solved`). `CHALLENGE_TITLES` gained "Prove your humanity".
