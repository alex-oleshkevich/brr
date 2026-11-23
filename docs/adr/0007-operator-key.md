# One operator key guards every TCP surface

Supersedes [ADR 0002](0002-no-auth-no-request-origin-checks.md).

brr runs on servers reachable over the internet and a tailnet, so "anyone who can connect may drive
every browser" no longer holds. One operator key now guards the TCP listener. It lives in
`$XDG_CONFIG_HOME/brr/operator.key` (one line, 43 base64url characters, mode 0600) and is read once
at start; it is never a setting, an environment variable or part of an API response. Without the
file there is no gate, as under ADR 0002, which keeps local development and the test suite
unchanged. With `server.public_url` set and no key file, the daemon refuses to start.

Over TCP every request needs one of: `Authorization: Bearer <operator key>`; the session cookie the
web UI gets from `POST /auth/login`; an OAuth access token (only on `/mcp`, `/mcp/*` and
`GET /v1/a/{id}`); or, for `/v1/extension-relay` only, `Origin: chrome-extension://<server.extension_id>`.
A short allowlist (`/login`, built UI assets, `POST /auth/login`, the OAuth endpoints) needs nothing.
Default deny covers every method, HEAD and OPTIONS included. The unix socket stays ungated: its
0600 mode already limits it to the user, and the CLI and `brr mcp` use only it.

OAuth is real: dynamic client registration, PKCE S256, `resource` bound to `<public_url>/mcp`,
single-use codes, rotating refresh tokens. It is served only when the key exists and `public_url`
is https or this machine; otherwise MCP clients send the key as a static bearer.

We chose one key over user accounts (one operator per daemon), over Caddy basic auth (a second
prompt, and the OAuth consent page breaks behind it) and over keeping `/mcp` open behind a proxy
exclusion (that left every browser to anyone with the URL).

## Consequences

- Cookie-authenticated writes and WebSocket upgrades must carry the daemon's own `Origin`; bearer
  requests skip the check. A cross-site page can no longer drive the daemon.
- Rotating the key signs every browser session out and deletes every OAuth grant, token and code.
- No rate limiting: a 256-bit key cannot be guessed, and behind a proxy every client would share one
  bucket and lock the operator out. Registration is capped at 1 000 clients instead.
- The local proxy forwarder of ADR 0002 is unchanged: it binds 127.0.0.1 and serves any local user.
