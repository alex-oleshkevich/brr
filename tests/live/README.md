# Live tests

Black-box tests of the running daemon over REST, MCP and the CLI. Bash, curl and jq only. A script lives here
only when a Rust test cannot cover it: a real process, network, install, or a whole flow over several surfaces.

```
just live                 # every NN-*.sh in order
just live 09-mcp          # one script (09, mcp and 09-mcp.sh also match)
```

`run.sh` builds once (`just build`), then runs each script against its own scratch daemon:
fresh `XDG_CONFIG_HOME`, `XDG_DATA_HOME`, `XDG_STATE_HOME` and `XDG_RUNTIME_DIR` under `mktemp -d`,
`BRR_SERVER__BIND=127.0.0.1:<free port>` and `BRR_VAULT__KEY_SOURCE=file`. The daemon log is
`$XDG_STATE_HOME/brr/daemon.log`. Afterwards the daemon gets SIGTERM, any browser still carrying this
run's instance ids is a failure (and is killed), and the scratch dirs are removed. Nothing touches the real
user's config, data or daemon.

Each script prints one line: `PASS|FAIL|SKIP <name> <reason>`. The exit code is non-zero on any FAIL.
A script exits 77 to skip.

| Variable | Effect |
| --- | --- |
| `BRR_TEST_CHROME` | Path to a Chromium binary. It is linked as `google-chrome-stable` first on the scratch daemon's `PATH`, so `build.detect` registers it as the system Build. Unset: the host's Chrome/Chromium on `PATH` is used. `62` needs Chrome for Testing: branded Chrome ignores `--load-extension`. |
| `BRR_LIVE_NETWORK=1` | Enables the network parts of `20` (headless_shell install, `build.available`), and `44` and `72`, which SKIP without it. |
| `BRR_TEST_CAMOUFOX` | Path to a Camoufox binary (`$HOME/.cache/brr-test/camoufox/camoufox-bin`, from `just camoufox-golden`); `40` and `75` use it. Unset or not executable: they SKIP with the reason. |
| `BRR_TEST_FPGEN_MODEL` | Directory of the unpacked fpgen model (`$HOME/.cache/brr-test/fpgen-model`); needed with `BRR_TEST_CAMOUFOX`. |
| `BRR_LIVE_RUSTFS_URL` | Where the rustfs part of `63` probes (default `http://127.0.0.1:9900`, access key `brradmin`, secret `brrsecret123`, bucket `brr-artifacts`, path-style). |
| `BRR_LIVE_TMPDIR` | Where the scratch dirs are made (default `/tmp`). Point it at a bigger disk for `44`, whose Camoufox install unpacks more than 2 GB. |
| `BRR_LIVE_KEEP=1` | Keeps each scratch dir (daemon log, script log) and prints its path. |
| `BRR_LIVE_NO_BUILD=1` | Skips `just build` and uses the existing `target/debug/brr`. |

A script that needs a browser SKIPs without one; `09`, `18` and `20` still run their browser-free part. A script
can pin a setting to the environment with a `# env: BRR_X__Y=1` comment line.

| Script | Covers |
| --- | --- |
| `01-errors` | §14: typed errors, exit codes 2/3/69, MCP `isError` text |
| `05-instances-tabs` | launch, tabs, navigation error, `InvalidTransition`, ephemeral dir removal |
| `09-mcp` | HTTP and stdio MCP, any `Host`, Client lifetime and Leases |
| `10-sigkill` | S1: `kill -9` the daemon, restart reconciles 5 browsers |
| `11-shutdown` | S2: SIGTERM stops every browser within `stop_timeout_s + 10` |
| `14-idle-reaping` | Tab reaping, last Tab blanked (I2), Instance idle → reaping → stopped, activity during grace (several minutes) |
| `18-metrics-doctor` | `/metrics`, `/v1/system/doctor`, `brr doctor` without a daemon and its exit code |
| `20-builds` | source/channel validation, system Builds not removable, doctor lists `xz`; network: headless_shell install, referenced Build refuses removal, other sources list versions |
| `30-tab-tools` | every Tab tool on `fixtures/m4/form.html`, two Clients (`LeaseHeld`, read-only success), `StaleRef`, `ElementNotFound`, CLI `-o` and MCP |
| `40-camoufox` | a Camoufox Instance: Tab tools, `EngineUnsupported` for `pdf`, `/cdp` refused, a persistent Profile keeps its cookie and its user agent |
| `44-camoufox-install` | the real install (about 2.2 GB download), assets, and either `build.installed` + `build.channel_moved` or `build.install_failed` consistent with `brr-compat.json` |
| `51-login` | `login` through MCP on a three-step site with TOTP, `credential_not_linked`, `LoginFailed` step 2, masking, `evaluate` refused on a page holding a filled secret, and the leak grep over every response, event, snapshot and `daemon.log` |
| `62-extension-relay` | the real companion extension in the test Chrome: attach shares only the fixture Tab, evaluate and `tab.open` round-trip, `stop` 409, Disconnect → `lost`; E3 companion Profile and `brr extension companion` zip. `BRR_LIVE_SLOW=1` adds the 30 s attach timeout |
| `63-backups` | backup passphrase never echoed, export → import on a second daemon with the cookie, wrong passphrase 400, `keep 1`, rustfs backup/restore (skipped without rustfs), scheduled backup at the next minute |
| `70-web-fetch` | local article and PDF: CLI YAML snapshot, REST JSON, MCP text, no tool with an `outputSchema`, paging without a new Instance, skipped `not_installed`, no fetch Instance left running |
| `72-web-search` | non-gating real search on DuckDuckGo, Brave and Google; PASS on results or a block, FAIL only on malformed output |
| `75-web-fetch-sites` | a local site that answers 403 to Chrome: the first fetch falls through to Camoufox, the next one starts with it; another host and explicit `engines` keep their order |

`40` and `75` seed the Camoufox Build and its fonts and model assets into the scratch database
(`seed_camoufox` in `lib.sh`, which restarts the daemon); nothing is written under `~/.cache/brr-test`.

Helpers live in `lib.sh`; every wait is a bounded `wait_until`.

Manual only (the Chrome 144+ "Allow remote debugging?" dialog cannot be scripted): (1) enable
`chrome://inspect/#remote-debugging` in a real Chrome 144+, attach by `install_name`, click Allow → attached;
(2) click Deny → 409 `attach_declined`; (3) ignore it 30 s → 504 Timeout.
