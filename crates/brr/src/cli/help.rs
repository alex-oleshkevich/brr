pub const START: &str = "\
Start here:
  brr prime                                            Agent guide, and what runs right now
  brr shot markdown https://example.com                Read one page, no profile needed
  brr web search 'rust async runtime'                  Search the web
  brr profile create work --template chromium-headless
  brr profile launch work --url https://example.com    Prints the ids used below: $INSTANCE, $TAB
  brr tab snapshot --tab-id $TAB                       Shows the page with a ref per element
  brr tab click --ref e5 --tab-id $TAB
  brr instance stop $INSTANCE

Add --help to any command for its options and examples, and --json for output to parse.
An option shown as --keep[=<true|false>] works alone as --keep; =false turns it off.

Exit codes: 0 ok, 1 internal error, 2 bad arguments, 3 not found, 4 conflict,
6 leased by another client, 16 element not found or stale ref, 22 timeout, 69 no daemon.";

pub fn group(path: &str) -> Option<&'static str> {
    Some(match path {
        "admission" => "See launches that wait for room",
        "artifact" => "Stored files: screenshots, PDFs, downloads, HARs",
        "backup" => "Back up profiles, and restore them",
        "batch" => "Run several tab tools in one call",
        "bitwarden" => "Use logins from a Bitwarden or Vaultwarden account",
        "build" => "Install browsers and manage their versions",
        "captcha" => "Captcha solving: provider, budget and past solves",
        "captcha settings" => "The captcha provider key, policy and budget",
        "client" => "Clients: who holds leases on tabs",
        "credential" => "Logins in the vault, for `brr tab login`",
        "extension" => "Browser extensions that profiles can use",
        "host" => "Remote machines that run browsers in Docker over SSH",
        "instance" => "Running browsers: list, inspect, stop, attach",
        "lease" => "Leases: who may change a tab or a browser",
        "limits" => "How many browsers and tabs may run",
        "login-check" => "Pages that prove a profile is still logged in",
        "mcp-call" => "The log of calls agents made over MCP",
        "oauth-grant" => "Apps allowed to connect to brr with OAuth",
        "pool" => "Proxy pools, sticky per profile or rotated per launch",
        "profile" => "Saved browser identities: create, launch, change, export",
        "profile bookmarks" => "Move a profile's bookmarks in and out",
        "profile cookies" => "Move a profile's cookies in and out",
        "profile extensions" => "The extensions a profile loads",
        "proxy" => "Proxies that browsers can use",
        "retention" => "How long stored files and events are kept",
        "settings" => "Read and change brr's settings",
        "shot" => "Capture or read one URL, without a profile or a tab",
        "storage" => "Where artifacts and backups are stored, and disk use",
        "storage backend" => "Local disk, S3 or Cloudflare R2",
        "system" => "The daemon's version, load and setup checks",
        "tab" => "Drive a page: navigate, look, click, type, read, capture",
        "template" => "Settings that new profiles start from",
        "usage" => "Browsers running over time, and proxy traffic",
        "web" => "Search the web, and read pages that block bots",
        _ => return None,
    })
}

// The registry summary is also the MCP tool description; these three speak to an MCP client.
pub fn about(op: &str) -> Option<&'static str> {
    Some(match op {
        "batch.run" => {
            "Run several tab tools in order in one call; it stops at the first step that fails. Use selectors, not refs: a ref goes stale when the page changes. The exit code is 0 even if a step failed, so check `failed` and `completed`; --json shows the output of every step"
        }
        "credential.update" => "Change a credential; options you leave out keep their value",
        "profile.import" => {
            "Import an exported archive as a new profile; the name gets a suffix when it is taken"
        }
        _ => return None,
    })
}

pub fn arg(op: &str, field: &str) -> Option<&'static str> {
    Some(match (op, field) {
        ("artifact.list", "kind") => "Only this kind of file",
        ("artifact.list", "profile_id") => "Only files of this profile (id)",
        ("batch.run", "steps") => {
            "JSON list of 1 to 50 steps, each {\"tool\": ..., \"args\": {...}}. A tool is a `brr tab` command with underscores, like press_key (all names: `brr mcp-tools`); put tab_id in the args of every step"
        }
        ("bitwarden.connect", "client_id") => {
            "The account's API key client_id, from Settings > Security > Keys"
        }
        ("bitwarden.items", "query") => "Only items with this text in the name, URI or username",
        ("captcha.stats", "days") => "Days to show, 1 to 30; default 7",
        ("client.create", "kind") => "What the client is; default cli",
        ("client.end", "client_id") => "Id from `brr client list`",
        ("credential.create" | "credential.update" | "credential.import", "profile_ids") => {
            "Profiles that may use it, by name or id; comma-separated or repeated"
        }
        ("bitwarden.link", "profile_ids") => {
            "Profiles that may use it, by name or id; comma-separated or repeated"
        }
        ("credential.create" | "credential.update", "username") => {
            "User name or email to log in with"
        }
        ("credential.create" | "credential.update", "password") => {
            "Password to log in with; it ends up in the shell history"
        }
        ("credential.import", "format") => "Browser that exported the CSV file",
        ("credential.import", "file") => "The exported passwords CSV",
        ("credential.create" | "credential.update", "site") => {
            "Site the login is for, like github.com"
        }
        ("events.list" | "events.watch", "since") => {
            "Only events after this one, by its number (seq)"
        }
        ("events.watch", "timeout_ms") => {
            "Return empty after this many milliseconds; default and maximum 30000"
        }
        ("extension.add", "ref") => {
            "Chrome Web Store id or URL, or addons.mozilla.org URL or slug; pass this or --file"
        }
        ("extension.add", "file") => "Extension package to upload; pass this or a ref",
        ("extension.add", "source") => {
            "Where the ref comes from; needed only for a bare addons.mozilla.org slug (amo)"
        }
        ("extension.add", "engine") => {
            "Engine of the --file package; default: read from the package"
        }
        ("host.create" | "host.update", "max_instances") => "Browsers it may run at once",
        ("host.create" | "host.update", "name") => "Name of the machine in brr",
        ("host.update", "enabled") => "Whether new browsers may start there",
        ("instance.launch", "admission") => {
            "When the browser limit is reached: wait, fail, or close an idle browser first"
        }
        ("instance.launch", "exclusive") => "Lease the whole browser, not only its first tab",
        ("instance.launch", "force") => {
            "Launch even if a newer browser version used the profile last"
        }
        ("instance.launch", "url") => {
            "Page to open; default: the last run's tabs, else the profile's start page"
        }
        ("instance.list", "since") => "Only runs from this time on, in epoch milliseconds",
        ("instance.list", "until") => "Only runs before this time, in epoch milliseconds",
        ("instance.list", "state") => "Only these states, comma-separated, like running,idle",
        ("instance.list", "template") => "Only runs of profiles from this template (name or id)",
        ("instance.promote", "name") => "Name for the new profile",
        ("instance.stop", "force") => "Stop it even while another client holds a lease on it",
        ("lease.acquire", "exclusive") => "Lease the whole browser; leave --tab-id out",
        ("lease.acquire", "tab_id") => "Tab to lease; pass this or --exclusive",
        ("limits.set", "admission") => {
            "JSON of launch defaults, like {\"default\":\"queue\",\"priority\":5,\"queue_timeout_s\":60}"
        }
        ("limits.set", "mode") => {
            "static: only the counts below; adaptive: also check free memory and load"
        }
        ("login_check.create" | "login_check.update", "site") => {
            "Origin of the site, like https://github.com"
        }
        ("login_check.create" | "login_check.update", "url") => {
            "Page that shows whether the profile is logged in"
        }
        ("login_check.create" | "login_check.update", "credential_id") => {
            "Credential for --auto-relogin; link it to the profile first"
        }
        ("mcp_call.list", "since") => "Only calls from this time on, in epoch milliseconds",
        ("mcp_call.list", "until") => "Only calls before this time, in epoch milliseconds",
        ("mcp_call.get", "id") => "Id from `brr mcp-call list`",
        ("oauth_grant.revoke", "id") => "Id from `brr oauth-grant list`, or `all`",
        ("pool.create" | "pool.update", "mode") => {
            "sticky: one proxy per profile; rotate: the next proxy on every launch"
        }
        ("pool.create" | "pool.update", "name") => "Name of the pool",
        ("profile.bookmarks_import", "data") => {
            "Bookmarks file to read (the HTML that browsers export)"
        }
        ("profile.cookies_import", "data") => "Cookies file to read",
        ("profile.cookies_export" | "profile.cookies_import", "instance_id") => {
            "Running browser to use; default: the profile's own"
        }
        ("profile.cookies_export", "format") => {
            "json: Playwright storageState; netscape: cookies.txt"
        }
        ("profile.cookies_import", "format") => {
            "json: storageState or a list of cookies; netscape: cookies.txt"
        }
        ("profile.create", "kind") => {
            "persistent keeps its data between runs, ephemeral starts clean each time; default persistent"
        }
        ("profile.create" | "profile.import", "name") => "Name for the new profile",
        ("backup.restore", "name") => "Name for the new profile; default: the name it had",
        ("profile.update", "name") => "New name",
        ("profile.create", "template") => {
            "Template to copy settings from (name or id), see `brr template list`"
        }
        ("profile.export", "passphrase") => "File with the passphrase that encrypts the archive",
        ("profile.export", "destination") => {
            "download: return the archive (default); storage: write it to the storage backend"
        }
        ("profile.import", "passphrase") => "File with the archive's passphrase",
        ("backup.restore", "passphrase") => {
            "File with the passphrase; default: the backup passphrase in the settings"
        }
        ("profile.import", "file") => "Archive from `brr profile export`",
        ("profile.reapply_template", "dry_run") => "Only show what would change",
        ("profile.list", "tag") => "Only profiles with this tag",
        ("proxy.create" | "proxy.update", "host") => "Host name or IP address of the proxy",
        ("proxy.create" | "proxy.update", "username") => "User name for the proxy, if it needs one",
        ("proxy.create" | "proxy.update", "password") => "Password for the proxy, if it needs one",
        ("proxy.update", "clear_password") => "Remove the stored password",
        ("proxy.import", "scheme") => "Scheme for lines that name none",
        ("proxy.import", "text") => {
            "File with one proxy per line: host:port, host:port:user:pass or a URL"
        }
        ("retention.sweep", "dry_run") => "Only show what would be deleted",
        ("storage.backend_set" | "storage.backend_test", "region") => "Region of the bucket",
        (
            "tab.click" | "tab.dblclick" | "tab.hover" | "tab.fill" | "tab.check" | "tab.uncheck"
            | "tab.select_option" | "tab.upload_file",
            "ref",
        ) => {
            "Element to act on, by its ref from `brr tab snapshot`, like e12; pass this or --selector"
        }
        (
            "tab.click" | "tab.dblclick" | "tab.hover" | "tab.fill" | "tab.check" | "tab.uncheck"
            | "tab.select_option" | "tab.upload_file",
            "selector",
        ) => "Element to act on, by CSS selector; pass this or --ref",
        ("tab.drag", "ref") => "Element to drag, by ref; pass this or --selector",
        ("tab.drag", "selector") => "Element to drag, by CSS selector; pass this or --ref",
        ("tab.type" | "tab.press_key", "ref") => {
            "Element to focus first, by ref; default: what has the focus"
        }
        ("tab.type" | "tab.press_key", "selector") => {
            "Element to focus first, by CSS selector; default: what has the focus"
        }
        ("tab.scroll", "ref") => "Element to bring into view, by ref; needs --into-view",
        ("tab.scroll", "selector") => {
            "Element to bring into view, by CSS selector; needs --into-view"
        }
        ("tab.screenshot", "ref") => "Capture only this element, by ref",
        ("tab.wait_for", "selector") => {
            "Wait until this CSS selector is visible; pass one of --selector, --text, --url, --network-idle"
        }
        ("tab.wait_for", "text") => "Wait until the page shows this text",
        ("tab.wait_for", "url") => "Wait for this URL; `*` matches anything",
        ("tab.await_human", "reason") => "What the person is asked to do",
        ("tab.await_human", "timeout_ms") => {
            "Give up after this many milliseconds, at most 3600000; default: captcha.human_wait_s"
        }
        ("tab.block_requests", "types") => {
            "Resource types to block, until you change it; comma-separated or repeated. Without --types and --patterns the block ends"
        }
        ("tab.console_messages", "limit") => "Newest messages to show; default 100",
        ("tab.network_log", "limit") => "Newest requests to show; default 100",
        ("tab.cookies_get", "urls") => {
            "Only cookies sent to this URL; repeat for more; default: the tab's page"
        }
        ("tab.cookies_set", "cookies") => {
            "JSON list like [{\"name\":\"a\",\"value\":\"1\",\"url\":\"https://example.com\"}]; expires is in Unix seconds"
        }
        ("tab.emulate", "device") => "Device to imitate, like \"iPhone 15\"",
        ("tab.login", "timeout") => {
            "Give up after this many milliseconds, 1 to 300000; default 60000"
        }
        ("tab.login", "submit") => {
            "Submit the form and follow the next steps (default); =false only fills it in"
        }
        ("tab.navigate", "url") => "Page to load",
        ("tab.open", "url") => "Page to load; default: an empty tab",
        ("tab.open", "instance_id") => "Browser to open it in, see `brr instance list`",
        ("tab.list", "instance_id") => "Only tabs of this browser",
        ("tab.storage_get" | "tab.storage_set" | "tab.storage_clear", "area") => {
            "localStorage or sessionStorage"
        }
        ("tab.type", "text") => "Text to type, key by key",
        ("tab.type", "delay") => "Milliseconds between keys; default 0",
        ("template.create" | "template.save_from_profile", "name") => "Name for the new template",
        ("template.update", "name") => "New name",
        ("usage.traffic", "days") => "Days to show, 1 to 90; default 7",
        ("web.fetch" | "web.fetch_many", "url") => "Page or PDF to read",
        ("web.fetch", "cursor") => {
            "next_cursor of an earlier fetch: read the next part, with no new browser"
        }
        ("web.fetch" | "web.fetch_many" | "web.search", "proxy") => {
            "Proxy or pool id, or `off`; default: the fetch.proxy setting"
        }
        ("web.fetch" | "web.fetch_many" | "web.search", "timeout") => {
            "Give up after this many milliseconds, 1 to 600000; default: fetch.timeout_s"
        }
        ("web.search", "limit") => "Results to return, 1 to 30; default 10",
        ("web.search", "region") => "Results for this country, as two lowercase letters like de",
        ("web.search", "engine") => "Search engine; default: the search.engine setting",
        ("usage.history", "window") => "1d: by hour; 7d: by 6 hours; default 1d",
        ("events.list", "limit") => "Events to show, 1 to 1000; default 100",

        (_, "accept") => "Accept the dialog; =false dismisses it",
        (_, "access_key_id") => "Access key id of the bucket",
        (_, "adaptive") => {
            "JSON of memory and load rules, like {\"min_free_ram_mb\":1024,\"max_load_per_core\":0.85}"
        }
        (_, "api_key") => "API key of the captcha provider",
        (_, "area") => "Capture only x,y,width,height in CSS pixels, like 0,0,800,600",
        (_, "artifact_id") => "Id from `brr artifact list`",
        (_, "artifacts_max_age_days") => "Delete artifacts older than this many days",
        (_, "artifacts_max_total_gb") => "Delete the oldest artifacts above this total, in GB",
        (_, "auto_relogin") => "Log in again with the credential when the check fails",
        (_, "backend") => "Where to store artifacts and backups",
        (_, "backup_id") => "Id from `brr backup list-all`",
        (_, "backup_keep") => "Backups to keep of this profile; older ones are deleted",
        (_, "backup_schedule") => "When to back up: daily@HH:MM or weekly@mon@HH:MM, local time",
        (_, "block") => "Do not load these resources; comma-separated or repeated",
        (_, "block_ads") => "Block ads and trackers",
        (_, "bucket") => "Bucket name",
        (_, "build_id") => "Id from `brr build list`",
        (_, "button") => "Mouse button; default left",
        (_, "cdp_url") => {
            "http://host:port or ws:// address of a browser started with remote debugging"
        }
        (_, "channel") => "Release channel, like stable or beta; pass this or --version",
        (_, "click_count") => "Clicks in a row, 1 to 3; default 1",
        (_, "client_id") => "Only this client, see `brr client list`",
        (_, "client_secret") => "The API key's client_secret",
        (_, "color_scheme" | "theme") => "Color scheme the page sees",
        (_, "concurrency") => "Pages to read at once, 1 to 4; default 3",
        (_, "cookies") => {
            "JSON list of cookies to set first, with all fields as in `brr tab cookies-get --json`"
        }
        (_, "credential_id") => "Id from `brr credential list`",
        (_, "css") => "CSS to add before the capture",
        (_, "cursor") => "Next page: the cursor that the last page printed",
        (_, "daily_solves") => "Paid captcha solves allowed per day",
        (_, "daily_usd_micros") => {
            "Money allowed per day, in millionths of a US dollar (5000000 is $5)"
        }
        (_, "default_policy") => {
            "Policy for profiles that set none. auto: solve captchas as they appear; on_demand: only with `brr tab solve-captcha`; human: ask a person; off: never"
        }
        (_, "delay") => "Wait this many milliseconds after the page is ready",
        (_, "description") => "One line on what it is for, up to 200 characters",
        (_, "device") => "Device to imitate, like \"iPhone 15\"",
        (_, "disk_quota_bytes") => "Most disk space the profile may use, in bytes",
        (_, "dismiss_cookies") => "Close cookie banners",
        (_, "display") => {
            "Without a window, in a window, or on a virtual screen; default: the profile's"
        }
        (_, "docker_url") => "SSH address of the machine: ssh://user@host or ssh://user@host:port",
        (_, "download_max_mb") => "Cancel downloads larger than this, in MB",
        (_, "dx") => "Pixels to scroll right; negative scrolls left",
        (_, "dy") => "Pixels to scroll down; negative scrolls up; default 500",
        (_, "end_reason") => "Only runs that ended for this reason",
        (_, "endpoint") => "S3 endpoint URL",
        (_, "engines") => {
            "Browsers to try, in this order; comma-separated or repeated; default: the fetch.engines setting"
        }
        (_, "events_days") => "Delete events older than this many days",
        (_, "expect_selector") => {
            "CSS selector that exists only when logged in; pass this or --expect-text"
        }
        (_, "expect_text") => "Text shown only when logged in; pass this or --expect-selector",
        (_, "expression") => {
            "JavaScript to run in the page; its value is printed, promises are awaited"
        }
        (_, "extension_id") => "Id from `brr extension list`",
        (_, "extensions") => {
            "JSON list like [{\"extension_id\":\"...\",\"auto_update\":true}]; replaces the whole list"
        }
        (_, "files") => "Files to put in the file input",
        (_, "format") => "Image format; default png",
        (_, "free_disk_floor_gb") => {
            "Refuse launches and downloads below this much free disk, in GB"
        }
        (_, "from_ts") => "Only events from this time on, in epoch milliseconds",
        (_, "full_page") => "Capture the whole page, not only the visible part",
        (_, "geolocation") => "JSON position, like {\"latitude\":52.5,\"longitude\":13.4}",
        (_, "group") => "Count per profile or per proxy",
        (_, "headers") => "JSON object of extra request headers",
        (_, "hide") => "CSS selector of elements to make invisible; they keep their space",
        (_, "host") => "Name or id, see `brr host list`",
        (_, "html") => "HTML to render instead of a URL, at most 1 MiB",
        (_, "human_fallback") => "Wait for a person when the provider fails (default)",
        (_, "human_wait_s") => "Seconds to wait for a person",
        (_, "include_released") => "Also show released leases",
        (_, "install_name") => {
            "Browser running on this machine: chrome, chrome-beta, chromium, brave or edge"
        }
        (_, "instance_id") => "Id from `brr instance list`",
        (_, "into_view") => "Scroll until the element of --ref or --selector is visible",
        (_, "item_id") => "Id from `brr bitwarden items`",
        (_, "items") => "JSON object of keys and text values",
        (_, "js") => "JavaScript to run before the capture",
        (_, "keep") => "Keep the page open and return its tab_id for `brr tab` commands",
        (_, "key") => "Key or combination, like Enter, Escape or Control+a",
        (_, "kinds") => "Only these kinds, comma-separated, like tab.opened,tab.closed",
        (_, "label") => "Text that names the client in lists",
        (_, "landscape") => "Turn the paper sideways",
        (_, "lease_id") => "Id from `brr lease list`",
        (_, "level") => "Only this level: log, info, warning or error",
        (_, "limit") => "Rows per page, 1 to 1000; default 100",
        (_, "locale") => "Language of the browser, like de-DE",
        (_, "login_check_id") => "Id from `brr login-check list`",
        (_, "login_url") => "Page with the login form; default: the site",
        (_, "margin") => "Page margin: one length like 10mm, or four (top right bottom left)",
        (_, "master_password") => "Master password of the account",
        (_, "max_instances") => "Browsers running at once",
        (_, "max_instances_per_engine") => {
            "JSON of browsers running at once per engine: {\"chromium\":8,\"camoufox\":4}"
        }
        (_, "max_instances_per_tag") => {
            "JSON of browsers running at once per profile tag, like {\"shop\":2}"
        }
        (_, "max_tabs_per_instance") => "Tabs in one browser",
        (_, "max_tabs_total") => "Tabs in all browsers together",
        (_, "mode") => "main: only the main content; full: the whole page; default main",
        (_, "modifiers") => "Keys to hold; comma-separated or repeated",
        (_, "network_idle") => "Wait until the network is quiet",
        (_, "notes") => "Free text, for people",
        (_, "offline") => "Cut the tab off from the network",
        (_, "ok") => "Only calls that worked; =false only calls that failed",
        (_, "order") => {
            "Newest first (desc, the default) or oldest first (asc); with --since always oldest first"
        }
        (_, "pages") => "Pages to print, like 1-3,5; default all",
        (_, "paper") => "Paper size: Letter, Legal, Tabloid, Ledger or A0 to A6",
        (_, "path_style") => "Put the bucket in the path of the URL, not in the host name",
        (_, "patterns") => {
            "URLs to block, until you change it; `*` matches anything, like *://ads.example.com/*; repeat for more"
        }
        (_, "pdf_scale") => "Zoom of the PDF, 0.1 to 2",
        (_, "pinned") => "Never close this profile's browser for being idle",
        (_, "pool") => "Name or id, see `brr pool list`",
        (_, "port") => "Port of the proxy",
        (_, "print_background") => "Print background colors and images",
        (_, "priority") => {
            "Place in the launch queue, 0 to 9; higher goes first; default: the profile's"
        }
        (_, "profile") => "Profile name or id, see `brr profile list`",
        (_, "prompt_text") => "Text to enter in a prompt dialog",
        (_, "proxy") => "Proxy id, see `brr proxy list`",
        (_, "proxy_id") => "Id from `brr proxy list`",
        (_, "proxy_ids") => "Proxies in the pool, by id; comma-separated or repeated",
        (_, "public_endpoint") => {
            "Address to use in download links, if it differs from the endpoint"
        }
        (_, "quality") => "Image quality, 1 to 100, for jpeg and webp; default 80",
        (_, "query") => "What to search for",
        (_, "r2_account_id") => "Cloudflare account id; it gives the endpoint",
        (_, "recency") => "Only results from the last day, week, month or year",
        (_, "reduced_motion") => "Ask the page to avoid animations",
        (_, "refresh") => "Ask the provider now, not the 10-minute cache",
        (_, "remove") => "CSS selector of elements to delete before the capture",
        (_, "return") => {
            "inline: the data; url: a download link; both; auto: a link only for large results; default auto. -o works with all"
        }
        (_, "scale") => "Device pixel ratio, 0.1 to 4",
        (_, "scheme") => "Protocol of the proxy",
        (_, "screen") => "Window size as WIDTHxHEIGHT; default 1280x720",
        (_, "secret_access_key") => "Secret access key; leave it out to keep the stored one",
        (_, "selector") => "Capture only this element, by CSS selector",
        (_, "selectors") => {
            "JSON of the form's CSS selectors, for sites where login fails: username_selector, password_selector, submit_selector, totp_selector"
        }
        (_, "server_url") => {
            "Bitwarden or Vaultwarden server; default: the bitwarden.server_url setting"
        }
        (_, "settings") => {
            "JSON of all settings, as in `brr profile get --json`; it replaces them, it does not merge"
        }
        (_, "source") => "Where the browser comes from, see `brr build available`",
        (_, "subject") => "Only events about one thing, as type:id, like tab:01J...",
        (_, "tab_id") => "Tab to use, see `brr tab list`",
        (_, "tags") => "Tags; comma-separated or repeated; on update they replace the old ones",
        (_, "template") => "Template name or id, see `brr template list`",
        (_, "timeout") => "Give up after this many milliseconds, 1 to 300000; default 30000",
        (_, "timezone" | "tz") => "Time zone of the browser, like Europe/Berlin",
        (_, "to_ref") => "Where to drop it, by ref; pass this or --to-selector",
        (_, "to_selector") => "Where to drop it, by CSS selector; pass this or --to-ref",
        (_, "to_ts") => "Only events up to this time, in epoch milliseconds",
        (_, "tool") => "Only calls of this MCP tool, see `brr mcp-tools`",
        (_, "totp") => "Secret for one-time codes: base32 text or an otpauth:// URI",
        (_, "transparent") => "Keep the background transparent; png and webp only",
        (_, "ua") => "User-Agent to send",
        (_, "unused_days") => "Delete builds and extensions unused for this many days",
        (_, "url") => "Page to capture; pass this or --html",
        (_, "urls") => "Pages or PDFs to read, 1 to 10",
        (_, "value") => "Text to fill in; it replaces what is there",
        (_, "values") => "Option to select, by value or label; repeat for more",
        (_, "version") => "Exact version from `brr build available`; default: the newest",
        (_, "via") => "Wait for the brr companion extension to connect; approve it in the browser",
        (_, "viewport") => "JSON page size, like {\"width\":1280,\"height\":720}",
        (_, "wait_for") => "Wait until this CSS selector is visible",
        (_, "wait_until") => "When the page counts as loaded; default load",
        _ => return None,
    })
}

pub fn examples(path: &str) -> &'static [&'static str] {
    match path {
        "artifact fetch" => &["brr artifact fetch $ARTIFACT -o report.pdf"],
        "batch run" => &[
            r#"brr batch run --steps '[{"tool":"fill","args":{"tab_id":"01J...","selector":"[name=q]","value":"brr"}},{"tool":"press_key","args":{"tab_id":"01J...","key":"Enter"}}]'"#,
        ],
        "build" => &[
            "brr build available --source cft",
            "brr build install --source chrome",
            "brr build list",
        ],
        "build install" => &[
            "brr build install --source chrome",
            "brr build install --source cft --channel beta",
            "brr build install --source cft --version 159.0.8154.112",
        ],
        "credential create" => &[
            "brr credential create github.com --username me --password $PASSWORD --profile-ids work",
        ],
        "credential import" => &["brr credential import passwords.csv --format chrome"],
        "events" => &[
            "brr events --kinds tab.opened,tab.closed --limit 20",
            "brr events --follow",
        ],
        "extension add" => &[
            "brr extension add https://addons.mozilla.org/en-US/firefox/addon/ublock-origin/",
            "brr extension add --file my-extension.zip",
        ],
        "instance attach" => &[
            "brr instance attach --cdp-url http://127.0.0.1:9222",
            "brr instance attach --install-name chrome",
        ],
        "instance list" => &["brr instance list --state running,idle"],
        "limits set" => &["brr limits set --max-instances 4"],
        "login-check create" => &[
            "brr login-check create work --site https://github.com --url https://github.com/settings --expect-text 'Public profile'",
        ],
        "profile" => &[
            "brr profile create work --template chromium-headless",
            "brr profile launch work --url https://example.com",
            "brr profile list",
        ],
        "profile cookies export" => {
            &["brr profile cookies export work --format netscape -o cookies.txt"]
        }
        "profile cookies import" => {
            &["brr profile cookies import work --format netscape -i cookies.txt"]
        }
        "profile create" => &[
            "brr profile create work --template chromium-headless",
            "brr profile create stealth --template camoufox-stealth --kind ephemeral",
        ],
        "profile export" => &["brr profile export work --passphrase pass.txt -o work.brr"],
        "profile import" => &["brr profile import --file work.brr --passphrase pass.txt"],
        "profile launch" => &[
            "brr profile launch work",
            "brr profile launch work --url https://example.com --display visible",
        ],
        "proxy create" => &["brr proxy create --scheme http --host proxy.example.com --port 8080"],
        "proxy import" => &["brr proxy import --scheme http --text proxies.txt"],
        "settings set" => &[
            "brr settings set ui.theme dark",
            "brr settings set idle.tab_min 30 idle.instance_min 60",
        ],
        "shot" => &[
            "brr shot markdown https://example.com",
            "brr shot screenshot https://example.com --full-page -o page.png",
        ],
        "shot markdown" => &["brr shot markdown https://example.com --remove 'nav, footer'"],
        "shot pdf" => &["brr shot pdf https://example.com --paper A4 --margin 10mm -o page.pdf"],
        "shot screenshot" => &[
            "brr shot screenshot https://example.com --full-page -o page.png",
            "brr shot screenshot https://example.com --device 'iPhone 15' --format webp -o phone.webp",
        ],
        "tab" => &[
            "brr tab list",
            "brr tab navigate https://example.com --tab-id $TAB",
            "brr tab snapshot --tab-id $TAB",
            "brr tab click --ref e5 --tab-id $TAB",
            "brr tab get-markdown --tab-id $TAB",
        ],
        "tab block-requests" => &[
            "brr tab block-requests --types image,font --tab-id $TAB",
            "brr tab block-requests --patterns '*://ads.example.com/*' --tab-id $TAB",
        ],
        "tab click" => &[
            "brr tab click --ref e5 --tab-id $TAB",
            "brr tab click --selector 'button[type=submit]' --tab-id $TAB",
        ],
        "tab emulate" => &[
            "brr tab emulate --device 'iPhone 15' --tab-id $TAB",
            r#"brr tab emulate --viewport '{"width":800,"height":600}' --timezone Europe/Berlin --tab-id $TAB"#,
        ],
        "tab evaluate" => &["brr tab evaluate 'document.title' --tab-id $TAB"],
        "tab fill" => &["brr tab fill 'me@example.com' --selector '#email' --tab-id $TAB"],
        "tab handle-dialog" => &["brr tab handle-dialog --accept=false --tab-id $TAB"],
        "tab navigate" => {
            &["brr tab navigate https://example.com --wait-until networkidle --tab-id $TAB"]
        }
        "tab open" => &["brr tab open --instance-id $INSTANCE --url https://example.com"],
        "tab press-key" => &[
            "brr tab press-key Enter --tab-id $TAB",
            "brr tab press-key Control+a --selector '#email' --tab-id $TAB",
        ],
        "tab screenshot" => &["brr tab screenshot --full-page -o page.png --tab-id $TAB"],
        "tab scroll" => &[
            "brr tab scroll --dy 800 --tab-id $TAB",
            "brr tab scroll --into-view --ref e40 --tab-id $TAB",
        ],
        "tab select-option" => {
            &["brr tab select-option --selector '#country' --values Poland --tab-id $TAB"]
        }
        "tab storage-set" => {
            &[r#"brr tab storage-set --area local --items '{"theme":"dark"}' --tab-id $TAB"#]
        }
        "tab upload-file" => {
            &["brr tab upload-file --selector 'input[type=file]' --files cv.pdf --tab-id $TAB"]
        }
        "tab wait-for" => &[
            "brr tab wait-for --text 'Order confirmed' --tab-id $TAB",
            "brr tab wait-for --url '*/dashboard*' --timeout 60000 --tab-id $TAB",
        ],
        "web" => &[
            "brr web search 'rust async runtime'",
            "brr web fetch https://example.com",
        ],
        "web fetch" => &[
            "brr web fetch https://example.com",
            "brr web fetch https://example.com --cursor $NEXT_CURSOR",
        ],
        "web fetch-many" => &["brr web fetch-many https://example.com https://example.org"],
        "web search" => &["brr web search 'rust async runtime' --recency month --limit 5"],
        _ => &[],
    }
}
