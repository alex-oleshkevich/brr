---
name: brr
description: Use for browsing with a real browser. Opens sites, reads or screenshots pages, fills forms, logs in, scrapes, and gets past logins, captchas and bot checks.
---

# brr

brr runs real browsers from saved Profiles and lets a person step in when you are stuck.

**If you can run the `brr` command, run `brr prime` first.** It prints the guide, plus what is running right now: installed
browsers, Profiles, open browsers and the web UI address. Run it again after your context is
cleared or compacted.

With MCP tools only, this page is the whole guide. The core loop, MCP tool names first and the CLI
command in brackets:

1. `profile_launch{profile, url}` (`brr profile launch <profile> --url <url>`). With no Profile
   yet, create one: `profile_create{name, template: "chromium-headless"}`.
2. `snapshot` to get element refs, then `get_markdown` to read the page.
3. `click{ref}`, `fill{ref, value}`, `navigate{url}`. Take a new snapshot after each change,
   because refs go stale.
4. Stuck on a captcha or login: `login{credential_id}` with a saved login, or
   `await_human{reason}` so the user finishes it in the brr web UI. Never ask for a password in
   chat.
5. `instance_stop{instance_id}` when done.

A one-off read of a public page: `brr shot markdown <url>`.

Read or search the web without a Profile: `web_search{query}` (`brr web search <query>`) and
`web_fetch{url}` (`brr web fetch <url>`) return clean content and handle bot checks. A long result
has `next_cursor`: pass it as `cursor` for the next part. `web_fetch{url, keep: true}` leaves the
Tab open and returns `tab_id` for the tab tools.

`batch_run{steps: [{tool, args}]}` runs several Browser tools in one call. Use it only for steps
you can plan without seeing the page in between, address elements by `selector` (refs go stale),
pass `tab_id` on every step, and take a `snapshot` after it stops on an error.

A brr on another machine answers 401 until you authenticate: send
`Authorization: Bearer <operator key>` on REST, `/mcp` and `/cdp` (Playwright
`connectOverCDP(url, { headers })`, Puppeteer `connect({ browserWSEndpoint, headers })`), or let
an OAuth-capable MCP client sign in. Read the key from the environment; never print it.
