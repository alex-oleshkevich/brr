# Operator key and real OAuth

Status: revision 3. Rev 2 folded in review AuthPlanReview (14 findings); rev 3 applies the AuthDecider decisions in section 12, which override anything earlier in this document. Approved for implementation by delegation (user away). Supersedes ADR 0002 (new ADR 0007).

## Request

1. Protect every remote surface of brr with one operator key. Generate the key into the repo's `.envrc` and deploy it to aresa and xps.
2. Remove the Caddy exclusions so `/mcp` is protected too. MCP clients still connect through OAuth: the consent page asks for the operator key, or reuses the operator's signed-in UI session.

## 1. Current state (measured 2026-11-20)

| Surface | Where | Auth today |
|---|---|---|
| REST: registry routes, `/v1/ops/{name}`, one-shots, archives | `crates/brr-daemon/src/http/ops.rs:56,68`, `http/oneshot.rs:27-43`, `http/profile_archive.rs:42-43` | none (`Brr-Client` only identifies) |
| SSE `/v1/events/stream` | `http/mod.rs:46`; UI reads it with `fetch` (`web/src/lib/api/events.svelte.ts:70-80`, `credentials` same-origin), so a cookie rides along | none |
| `/mcp` | `http/mod.rs:48`, `mcp/mod.rs:272` | none, on every listener |
| OAuth | `http/oauth.rs:43-48` | fake: `allow` issues a code with no check (an open redirect, `oauth.rs:83-102`), `token` returns ULIDs nobody validates, `register` echoes anything |
| WS `/cdp` | `http/cdp.rs:45` | none |
| WS `/v1/tabs/{id}/screencast?client_id=` | `http/screencast.rs:34`; UI `LiveView.svelte:116`, same-origin (`live/protocol.ts:81-84`) | none |
| WS `/v1/clients/{id}/presence` | `http/mod.rs:47` | none; only the CLI/stdio MCP use it, over the unix socket |
| WS `/v1/extension-relay` | `http/relay.rs:19-31` | `Origin` must be any extension origin (the only check; the id is not pinned) |
| `/v1/a/{public_id}` | `http/artifacts.rs:38` | 128-bit capability in the path |
| `/metrics`, `/openapi.json`, UI | `http/mod.rs:44-45,50` | none |
| Unix socket | `run.rs:21` (`SOCKET_MODE` 0600, applied at `run.rs:72`), same router, no `ConnectInfo` (`run.rs:86` vs `89`) | file permissions |
| aresa | `deploy/compose.yaml`: Caddy `basic_auth` on everything except `@agent` = `/mcp`, `/mcp/*`, `/.well-known/oauth-*`, `/oauth/token`, `/oauth/register`; bcrypt hash committed | basic auth, MCP open to the internet |
| xps | `deploy/compose.xps.yaml`: `100.115.50.8:9898` on the tailnet | none; tailnet is the boundary |

Facts for the design:
- The TCP listener carries `ConnectInfo<SocketAddr>`; the unix one does not. The gate wraps only the TCP router clone, so the unix socket stays trusted.
- The CLI and `brr mcp` only ever use the unix socket (`remote.rs:51-52`).
- `Mac::verify_slice` (`hmac 0.13`) is the constant-time comparison already used (`brr-bitwarden/src/crypto/mod.rs:138`).
- 128-bit random ids come from `rand::random::<u128>()` (`services/artifacts/mod.rs:241`); ULIDs are not random enough for tokens.
- `settings.get` returns the whole `Settings` (`ops/settings.rs:97-98`) and `settings.set` writes `config.toml`: a secret cannot be a settings field (`settings.rs:114`).
- The image sets `XDG_CONFIG_HOME=/data/config` on the `brr-data` volume (`deploy/Dockerfile:37`).
- The daemon container mounts the docker socket, so container env is readable via `docker inspect`.
- Compose files use uncloud `{{ }}` actions; `${VAR}` interpolation from the shell is unproven.
- `oauth.rs:51-56` `origin()` trusts `X-Forwarded-Proto` + `Host`; on xps (no proxy) both are client-controlled.
- The SPA fallback serves `index.html` for every unknown path (`http/ui.rs:17-21`); build assets live under `/_app/` (`web/svelte.config.js:7`).
- Latest migration is `0010_mcp_calls.sql`.
- `.envrc` does not exist and is not in `.gitignore`.

## 2. Outside facts

| Fact | Status |
|---|---|
| MCP auth spec 2026-07-28: server returns 401 + `WWW-Authenticate: Bearer resource_metadata="…"`; PRM (RFC 9728) `resource` equals the MCP URL exactly; AS metadata (RFC 8414); PKCE S256; clients send `resource` (RFC 8707) and compare `iss` (RFC 9207); tokens never in the query | read from modelcontextprotocol.io/specification/2026-07-28/basic/authorization |
| Claude connectors start OAuth only on a 401; DCR by default, CIMD only when advertised; callback `https://claude.ai/api/mcp/auth_callback`; token endpoint takes form-encoded bodies; refresh tokens must rotate for public clients; 10 s timeouts | claude.com/docs/connectors/building/authentication |
| Claude Code (`--header "Authorization: Bearer …"`), Codex (`bearer_token_env_var`, `http_headers`, OAuth via DCR/CIMD), Cursor (`headers` with `${env:…}`, OAuth via DCR) accept a static bearer header | vendor docs |
| Browser WebSocket cannot set headers; same-origin cookies ride on the upgrade; an Origin check is needed against cross-site hijacking | OWASP WebSocket cheat sheet |
| Playwright `connectOverCDP(url, {headers})` sends headers on the connect request | playwright.dev docs; that they reach the WS upgrade is verified in the live test |
| `SameSite=Strict` cookies are not sent on a cross-site top-level navigation; `Lax` are, but not on cross-site POST or iframes | web.dev SameSite explainer |
| MCP security considerations: AS endpoints over HTTPS; redirect URIs https or localhost; exact `redirect_uri` match; `resource` required on authorize and token; tokens audience-checked | modelcontextprotocol.io 2026-07-28 security considerations |
| Caddy `reverse_proxy` sets `X-Forwarded-Proto/Host` itself and appends to `X-Forwarded-For` | caddyserver.com reverse_proxy docs |

## 3. Architecture

```mermaid
flowchart LR
  TCP[TCP listener] --> GATE{auth gate}
  UNIX[unix socket 0600] --> R[router]
  GATE -->|public allowlist: method + exact path| R
  GATE -->|Bearer operator key| R
  GATE -->|session cookie, Origin checked on writes/WS| R
  GATE -->|Bearer OAuth token, audience = MCP URL| R
  GATE -->|relay WS from the pinned extension origin| R
  GATE -->|else| DENY[401 JSON / 302 /login for UI pages / 401 + WWW-Authenticate under /mcp]
  R --> OAUTH[oauth: register, authorize, token]
  OAUTH --> DB[(oauth_client, oauth_grant, oauth_code, oauth_token)]
```

- **Key source.** `$XDG_CONFIG_HOME/brr/operator.key`: one line, must be mode 0600 and owned by the daemon user, else the daemon refuses to start with a message naming the file and `chmod 600`. Read once at startup. Not a settings field, not an env var, never in an API response. No file → no gate, behavior exactly as today (local development, every existing test).
- **Public URL.** New non-secret setting `server.public_url` (`BRR_SERVER__PUBLIC_URL`, e.g. `https://brr.aresa.me`, `http://100.115.50.8:9898`). It is the only source for `issuer`, endpoint URLs, PRM `resource` (`<public_url>/mcp`, frozen string), `iss`, the CSRF origin comparison and the cookie `Secure` flag. `origin()` from forwarded headers is deleted.
- **OAuth is served only when** a key exists and `public_url` is `https` (or `http://localhost` / `127.0.0.1`). Otherwise the well-known, register, authorize and token routes are 404 and `/mcp` takes the operator key or a cookie only (xps: plain HTTP on the tailnet).
- The gate is one axum middleware layered on the TCP router clone in `run.rs`, outside `nest_service("/mcp")`, the SPA fallback and every WebSocket upgrade. Default deny; HEAD and OPTIONS get no exemption. No CORS layer.

Review record: rev 1 reviewed by AuthPlanReview (grok); all 14 findings accepted; section 10 lists the cuts.

## 4. Credentials

| Credential | Who uses it | Accepted on |
|---|---|---|
| `Authorization: Bearer <operator key>` | scripts, REST, static-header MCP configs (Claude Code, Codex, Cursor), Prometheus, Playwright/Puppeteer `/cdp` | everything |
| Session cookie `brr_session` | the web UI, its SSE and WebSockets, the standalone viewer tab | everything |
| OAuth access token | OAuth MCP clients (Claude connectors, Cursor, Codex login) | `/mcp`, `/mcp/*`, `GET /v1/a/{public_id}` (artifact URLs the tools hand out) |
| `Origin: chrome-extension://<id>` equal to setting `server.extension_id` | the companion extension | `GET /v1/extension-relay` upgrade only; setting unset → denied on TCP |
| none | public allowlist | `GET /login`, `GET /_app/*` (embedded build assets only, never the SPA fallback), `GET /favicon.png`, `POST /auth/login`; when OAuth is served: `GET /.well-known/oauth-authorization-server`, `GET /.well-known/oauth-protected-resource`, `GET /.well-known/oauth-protected-resource/mcp`, `POST /oauth/register`, `GET /oauth/authorize`, `POST /oauth/token` |

Rules:
- Operator key: 32 random bytes, base64url (43 chars). At startup the daemon keeps `tag = HMAC-SHA256(label, key)` with a fixed label as the MAC key and zeroizes the key. A candidate is checked with `verify_slice(tag)` over `HMAC-SHA256(label, candidate)`: constant-time and length-independent.
- No rate limiting: a 256-bit key is not brute-forceable, and behind Caddy every client would share one bucket and lock the operator out. Registration is bounded by caps (section 5).
- Session cookie: `<expiry>.<mac>`, mac = HMAC-SHA256 keyed with the operator key over `"brr session" || expiry`. `HttpOnly; SameSite=Lax; Path=/; Max-Age=30 days`; `Secure` when `public_url` is https. Rotating the key signs everyone out.
- CSRF: a cookie-authenticated request that is not GET/HEAD, and every cookie-authenticated WebSocket upgrade, must carry `Origin` equal to `public_url` (no `public_url` → `http://` + the request's `Host`); missing or `null` Origin → 403. Bearer requests skip this check.
- `/login` and the consent page send `X-Frame-Options: DENY` and `Content-Security-Policy: frame-ancestors 'none'`. Login and Allow are POSTs only.
- `next` after login must start with a single `/` and not `//` or `/\`; anything else becomes `/`.
- The key, cookie values, authorization codes and tokens never reach logs, events, the MCP call log or API responses.
- Rotation: the daemon stores `sha256(tag)` in the `meta` table. At startup, if it differs, all `oauth_*` rows are deleted before serving and an event `auth.key_rotated` is recorded.

## 5. OAuth, made real

Kept: endpoint paths, DCR. AS metadata keeps `issuer`, `code_challenge_methods_supported: ["S256"]`, `token_endpoint_auth_methods_supported: ["none"]`, and adds `authorization_response_iss_parameter_supported: true`, `scopes_supported: ["mcp"]`. PRM: `resource = <public_url>/mcp`, `authorization_servers = [<public_url>]`.

- `register`: `redirect_uris` 1–5 entries, each ≤ 512 chars, `https://…` or `http://localhost[:port]/…`, `http://127.0.0.1[:port]/…`, `http://[::1][:port]/…` (host compared exactly, so `localhost.evil.com` fails); `client_name` ≤ 128 chars. `client_id` = 128-bit random hex. At 1 000 clients → 429 `temporarily_unavailable`; nothing is evicted. Clients without a grant are deleted after 24 h by the existing retention sweep.
- `GET /oauth/authorize`: requires `response_type=code`, a known `client_id`, `redirect_uri` byte-equal to a registered one, `code_challenge` with `code_challenge_method=S256`, and `resource` byte-equal to `<public_url>/mcp`. Bad client or redirect → an error page, never a redirect. Other errors → redirect with `error`, `state`, `iss`. Otherwise the consent page shows the client name and the full redirect URI (a warning line for a loopback address), plus Allow (signed in) or an operator key field and Allow.
- `POST /oauth/authorize`: re-validates all of the above; requires a cookie (Origin checked) or a correct key in the form. Stores a code (256-bit, sha256 at rest, 60 s) with client, redirect_uri, challenge, resource; redirects with `code`, `state`, `iss`. Deny → `error=access_denied` with `state`, `iss`.
- `POST /oauth/token` (form-encoded; JSON too):
  - `authorization_code`: `DELETE FROM oauth_code WHERE hash = ? AND expires_at > ? RETURNING …` (one statement: single use without a race); checks client, redirect_uri, `resource` (required, equal) and the S256 verifier. Creates a grant (client, resource) and issues an access token (256-bit, 1 h) and a refresh token (256-bit, 30 d), stored as sha256 hashes.
  - `refresh_token`: `UPDATE oauth_token SET used_at = ? WHERE hash = ? AND kind = 'refresh' AND used_at IS NULL AND expires_at > ? RETURNING grant_id`. No row while the hash exists → the grant is revoked (reuse) → `invalid_grant`. Otherwise a new access + refresh pair on the same grant.
- `/mcp` and `/mcp/*`: every auth failure, whatever `Accept` says, → `401` with `WWW-Authenticate: Bearer resource_metadata="<public_url>/.well-known/oauth-protected-resource/mcp", scope="mcp"`, plus `error="invalid_token"` when a token was presented. An OAuth token passes only when unexpired, its grant is not revoked, and the grant's resource equals `<public_url>/mcp`.
- Grants are listed and revocable in Settings › Agents (client name, redirect host, created, last used, Revoke, Revoke all). Connection snippets there show `<operator key>` as a placeholder; brr never shows the key.

## 6. Flows

### 6.1 UI sign-in
1. A non-public path with no valid credential: `GET` with `Accept: text/html` outside `/mcp` → `302 /login?next=<path>`; anything else → `401` JSON `{code: "Unauthorized", message: "sign in with the operator key"}`. The UI's API client and SSE reader redirect to `/login` on that 401.
2. `/login` (embedded UI route): one password field "Operator key"; POST `/auth/login` `{key, next}`.
3. Good key → `Set-Cookie brr_session`, `303` to `next`. Bad key → 401, the form shows "Wrong operator key".
4. `POST /auth/logout` clears the cookie; a Sign out entry in the UI menu.

### 6.2 MCP client with OAuth (aresa)
1. `/mcp` → 401 + `WWW-Authenticate` → PRM → AS metadata → `POST /oauth/register` → browser opens `/oauth/authorize`.
2. Signed in to the UI (the Lax cookie reaches the cross-site navigation) → Allow. Otherwise → key → Allow.
3. `code` + `iss` → `POST /oauth/token` with `resource` → tokens → `/mcp` with the bearer.

### 6.3 Static header (both hosts)
`Authorization: Bearer <operator key>` (Claude Code `--header`, Codex `bearer_token_env_var`, Cursor `headers`). The only remote MCP path on xps.

### 6.4 Playwright / Puppeteer over `/cdp`
`connectOverCDP('wss://brr.aresa.me/cdp?profile=…', { headers: { Authorization: 'Bearer …' } })`; Puppeteer `headers`. `brr prime` and the agent skill show these forms.

### 6.5 Local CLI, stdio MCP
Unchanged: unix socket.

### 6.6 Companion extension
Allowed only from `chrome-extension://<server.extension_id>`. aresa and xps leave `extension_id` unset until the extension has a pinned id, so the relay is closed there.

## 7. Acceptance criteria

```
AC-1  GIVEN operator.key present WHEN an unauthenticated TCP request hits every route (each op in ops::all(), the oneshot aliases
      /v1/{screenshot,pdf,mhtml,markdown,content,links}, archive raw routes, SSE, /mcp, /mcp/x, /cdp, screencast, presence, relay,
      /v1/a/{id}, /metrics, /openapi.json, /, /settings, HEAD and OPTIONS variants) THEN 401 (302 /login for HTML GETs outside /mcp).
      Verify: one integration test over the full route list, so a route added later without the gate fails it.
AC-2  GIVEN no operator.key THEN every existing test passes unchanged.
AC-3  GIVEN operator.key WHEN the CLI or `brr mcp` uses the unix socket THEN no credential is needed. Verify: integration test.
AC-4  UI: no cookie → /login; wrong key → "Wrong operator key"; right key → back to `next` with the cookie; SSE, screencast and the
      viewer tab work; Sign out clears it; `next=//evil.com` lands on /. Verify: Playwright e2e.
AC-5  Cookie POST or WS upgrade with a foreign, missing or `null` Origin → 403; Bearer POST without Origin → OK. Verify: integration test.
AC-6  OAuth happy path (https public_url): register → authorize with key → code + iss → token with PKCE and resource → /mcp tools/list.
      Verify: integration test as the client; live on aresa with Claude Code OAuth.
AC-7  OAuth negatives: unknown client and unregistered redirect_uri → error page, no Location; missing PKCE, wrong verifier, missing or
      wrong resource, reused code, expired code, refresh reuse (grant then revoked), revoked grant → rejected; 1 001st registration → 429;
      two concurrent redemptions of one code → exactly one succeeds. Verify: integration tests.
AC-8  /mcp failures (no token, bad token, Accept text/html) → 401 with the exact WWW-Authenticate; PRM resource == <public_url>/mcp;
      metadata advertises S256 and iss support. Verify: integration test.
AC-9  http public_url (xps) → OAuth routes 404; operator key bearer works on REST, /mcp, /cdp. Verify: integration test + live script.
AC-10 Key rotation → cookies rejected and all oauth rows gone at the next start. Verify: integration test.
AC-11 Marker key, cookie, code and token values never appear in daemon.log, events, mcp_call rows or responses. Verify: integration test.
AC-12 /login and consent carry X-Frame-Options DENY and frame-ancestors 'none'. Verify: integration test.
AC-13 Deploy: aresa (no basic_auth, no @agent) and xps: unauthenticated `/v1/system/info` → 401, `/mcp` → 401 (+ challenge on aresa);
      with the key → 200; UI login in a browser; Claude Code connects via OAuth to aresa and via bearer to xps. Verify: live after deploy.
```

## 8. Types, config, data

```rust
// brr-core settings, `server` section (non-secret)
pub public_url: Option<Url>,      // BRR_SERVER__PUBLIC_URL
pub extension_id: Option<String>, // BRR_SERVER__EXTENSION_ID, 32 chars a-p

// brr-daemon, loaded in run.rs, held in App, never serialized
pub struct OperatorKey { tag: [u8; 32] }

// brr-core error
Unauthorized,                     // 401, code "Unauthorized"
```

```sql
-- crates/brr-store/src/migrations/0011_oauth.sql
CREATE TABLE oauth_client (id TEXT PRIMARY KEY, name TEXT NOT NULL, redirect_uris TEXT NOT NULL, created_at INTEGER NOT NULL);
CREATE TABLE oauth_grant (id TEXT PRIMARY KEY, client_id TEXT NOT NULL REFERENCES oauth_client(id) ON DELETE CASCADE,
  resource TEXT NOT NULL, created_at INTEGER NOT NULL, last_used_at INTEGER, revoked_at INTEGER);
CREATE TABLE oauth_code (hash TEXT PRIMARY KEY, client_id TEXT NOT NULL, redirect_uri TEXT NOT NULL, challenge TEXT NOT NULL,
  resource TEXT NOT NULL, expires_at INTEGER NOT NULL);
CREATE TABLE oauth_token (hash TEXT PRIMARY KEY, grant_id TEXT NOT NULL REFERENCES oauth_grant(id) ON DELETE CASCADE,
  kind TEXT NOT NULL, expires_at INTEGER NOT NULL, used_at INTEGER);
```

Lifetimes are constants (code 60 s, access 1 h, refresh 30 d, session 30 d). Ops `oauth_grant.list` / `oauth_grant.revoke` in the system toolset; CLI and REST come from the registry.

### 8.5 Deploy
- `.envrc` (new, added to `.gitignore`): `export BRR_OPERATOR_KEY=<generated>`.
- `scripts/deploy.sh`: refuses an empty `BRR_OPERATOR_KEY`; writes it over ssh into the volume as `/data/config/brr/operator.key` (uid 1000, mode 0600) before `uc deploy`. The key never goes into `environment:`.
- `compose.yaml`: `BRR_SERVER__PUBLIC_URL: https://brr.aresa.me`; the Caddy block loses `@agent`, `basic_auth` and the bcrypt hash; plain `reverse_proxy`. `compose.xps.yaml`: `BRR_SERVER__PUBLIC_URL: http://100.115.50.8:9898`.

## 9. How the pieces connect
- `http/auth.rs` (new): gate middleware, `/auth/login`, `/auth/logout`, cookie mac, key check. `run.rs` loads `operator.key` and layers the gate on the TCP router only.
- `http/oauth.rs`: rewritten on `brr_store::oauth`; uses `public_url` and the key and cookie checks from `auth.rs`.
- UI: `web/src/routes/login/+page.svelte`; `api/client.ts` and `api/events.svelte.ts` redirect on 401; Sign out in the menu; Settings › Agents grants list and snippets.
- Docs: `brr prime`, `skills/brr/SKILL.md`, requirements §13, ADR 0007 replacing 0002.

## 10. Rejected / cut
- Caddy basic auth plus the app key: two prompts; consent breaks behind it.
- Auth on the unix socket: 0600 already limits it to the user.
- Key in env or `Settings`: visible in `docker inspect`, returned by `settings.get`.
- Rate limiting: see section 4.
- Grants surviving key rotation: rotation must cut off anyone who had the key.
- Public `/v1/a/{id}`: contradicts "nothing without the key"; share links stay bead brr-36s.
- `SameSite=Strict`: breaks session reuse on the consent page.
- OAuth over plain HTTP: compliant clients refuse it.
- DCR eviction, CIMD, JWTs, scopes beyond `mcp`, HKDF, configurable lifetimes, a server-side session table, a copy-the-key button.

## 11. Open questions
1. Session length 30 days? (proposed)
2. `/metrics` behind the key too (Prometheus sends the bearer)? (proposed yes)
3. Local daemon stays unauthenticated unless `operator.key` exists? (proposed yes)

## 12. Rev 3 decisions and corrections (override sections 1–11)

Decisions:
1. Session 30 days. `/metrics` behind the key. No `operator.key` → no gate, **unless** `server.public_url` is set: then the daemon refuses to start ("operator.key missing; brr will not serve a public URL without it").
2. xps is bearer-only; when OAuth is not served, `/mcp` 401 carries `WWW-Authenticate: Bearer realm="brr"` (no `resource_metadata`), body "send Authorization: Bearer <operator key>".
3. An unknown `client_id` (1–64 chars `[A-Za-z0-9_-]`) at authorize whose `redirect_uri` passes the register rules is adopted (row created, name `unregistered client`, counted against the cap): Joi reuses client ids from the old fake registration. Malformed id or bad redirect → error page.
4. Key rotation deletes `oauth_grant`, `oauth_token`, `oauth_code`, keeps `oauth_client`. Fingerprint table `oauth_key(id INTEGER PRIMARY KEY CHECK(id=1), fingerprint TEXT NOT NULL)` = sha256(verify_tag); first key records it without an event. No `meta` table exists.
5. Refresh reuse grace: a refresh token reused within 60 s of its first use gets a new pair; after 60 s the grant is revoked. Refresh `resource` optional; if present must equal.
6. Loopback redirect URIs match scheme, host and path exactly and ignore the port (RFC 8252 §7.3); others byte-equal. `scope` is ignored, never an error.
7. CSRF Origin passes when its origin equals the `public_url` origin, or its host[:port] equals the request `Host`; missing/`null` → 403. `/login` and consent send `Referrer-Policy: same-origin`.
8. Compose files stay untracked; edited in place. Companion relay stays closed on both hosts.

Corrections:
- Migration number: next free at implementation time (`0011_profile_last_tabs.sql` exists → `0012_oauth.sql`).
- Key file: mode & 0o077 == 0; content exactly 43 base64url chars after trimming one trailing `\n`; else refuse to start.
- `public_url`: scheme://host[:port], path `/`, no query/fragment/userinfo, else refuse to start. All derived strings use the ASCII origin (no trailing slash): `issuer` = `authorization_servers[0]` = `iss` = origin; `resource` = origin + `/mcp`. `public_url` and `extension_id` are restart-required settings.
- Keys: at startup `verify_tag = HMAC-SHA256(label, key)` and `session_key = HMAC-SHA256(key, "brr session v1")`, then zeroize the key; cookie mac = HMAC-SHA256(session_key, expiry).
- Login API: `POST /auth/login` JSON `{key}` → 204 + `Set-Cookie`, or 401 `{code:"Unauthorized"}`; `POST /auth/logout` → 204 clearing the cookie. The UI navigates to `next` itself after resolving it against `location.origin`, keeping it only when same-origin and the raw value has no control characters, whitespace or `\`; else `/`.
- `/login` renders outside the app layout and makes no API calls; the 401 → `/login` redirect is skipped on `/login`.
- Token endpoint: `client_id` from the form or the Basic-auth username; unknown client → 401 `invalid_client`. Success → `{access_token, token_type:"Bearer", expires_in:3600, refresh_token, scope:"mcp"}` with `Cache-Control: no-store`.
- Deploy: `/.envrc` in `.gitignore` before creating it, and `.envrc` in `deploy/Dockerfile.dockerignore`. `deploy.sh` writes the key through stdin into the running container (`umask 077`, write `.tmp`, `mv -f`), fails when no container runs, never puts it in argv or `environment:`; image pruning keeps the running and the previous image.
- AC-13: live OAuth is exercised with a scripted client (register → authorize by POSTing the key → token → tools/list → refresh); interactive Claude Code OAuth and Joi Reconnect are left to the operator.

Accepted risk: strangers can fill the 1 000-client cap and block new registrations for 24 h; the static bearer still works.
