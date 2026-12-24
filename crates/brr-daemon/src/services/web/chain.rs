use std::{sync::Arc, time::Duration};

use brr_captcha::detect::{DETECT_JS, parse_detected};
use brr_core::{
    ArtifactKind, Build, BuildChoice, BuildSource, BuildState, CaptchaPolicy, ConflictReason,
    Download, EndReason, Error, InstanceId, Page as ListPage, PoolId, Profile, ProfileKind,
    ProfileSettings, Proxy, ProxyChoice, ProxyId, Settings, TabId, WaitUntil, compare_versions,
    web::{
        Attempt, AttemptOutcome, BlockReason, CaptchaOutcome, ContentMode, ContentType, FetchProxy,
        SearchEngine, SearchHit, SolvedBy,
    },
};
use brr_engine::{
    Navigated,
    page::{ClickOptions, MouseButton, Page, Target, WaitCondition},
};
use brr_store::{artifact, build, instance, pool, profile, proxy};
use reqwest::Url;
use serde_json::Value;
use tokio::{
    sync::{
        broadcast::{self, error::RecvError},
        oneshot,
    },
    time::{self, Instant},
};
use tracing::warn;

use super::{pdf, search, serp};
use crate::{
    app::{App, CallClient},
    internal,
    ops::{TabCall, invalid},
    services::{
        artifacts,
        captcha::{self, solve_now},
        events::Published,
        instances::LaunchRequest,
        oneshot::ensure_builtin_profile,
    },
};

#[cfg(test)]
mod tests;

const FETCH_TEMPLATE: &str = "fingerprint-chromium-headless";
const FETCH_DOWNLOAD_MAX_MB: u64 = 20;
const PDF_EXTERNAL_PREF: &str = "plugins.always_open_pdf_externally";
const PDFJS_DISABLED_PREF: &str = "pdfjs.disabled";
const PROFILE_FIELD: &str = "fetch.profile";
const PROFILE_HELP: &str = "the fetch Profile must be Ephemeral with captcha off; set it back, or point fetch.profile at a Profile that is";
const PROXY_FIELD: &str = "proxy";
const PROXY_OFF: &str = "off";
const PROXY_HELP: &str = "use the id of a proxy or a pool, or \"off\"";
const URL_FIELD: &str = "url";
const DOWNLOAD_HELP: &str = "this URL downloads a file instead of showing a page; open it in a Tab with navigate to save the download";
const PDF_TOO_LARGE: &str = "the PDF is larger than the fetch Profile's download_max_mb";
const NO_BROWSER: &str = "an installed browser for web fetch (install one: brr build install --source fingerprint_chromium)";
const NOT_INSTALLED: &str = "not_installed";
const SYSTEM_CHROME: &str = "chrome";
const DOWNLOAD_COMPLETED: &str = "download.completed";
const DOWNLOAD_CANCELLED: &str = "download.cancelled";
const DOWNLOAD_TOO_LARGE: &str = "too_large";
const DOWNLOAD_CANCELLED_CODE: &str = "download_cancelled";
const DELETE_REASON: &str = "web_fetch";
const DOWNLOADS_PAGE: u32 = 100;
const HTTP_FORBIDDEN: u16 = 403;
const HTTP_TOO_MANY: u16 = 429;
const HTTP_UNAVAILABLE: u16 = 503;
const NETWORK_IDLE_WAIT: Duration = Duration::from_secs(3);
const POLL: Duration = Duration::from_millis(250);
const CLICK_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_MESSAGE_CHARS: usize = 500;
const MAX_TITLE_CHARS: usize = 500;
const MS_PER_S: u64 = 1000;
const MAX_TIMEOUT_MS: u64 = 600_000;
const TIMEOUT_FIELD: &str = "timeout";
const TIMEOUT_HELP: &str = "must be within 1..=600000 ms";
const ENGINES_FIELD: &str = "engines";
const ENGINES_HELP: &str = "list at least one browser source, e.g. [\"fingerprint_chromium\"]";

pub struct Request {
    pub url: String,
    pub engines: Option<Vec<BuildSource>>,
    pub proxy: Option<String>,
    pub locale: Option<String>,
    pub timeout: Option<u64>,
    pub keep: bool,
    pub reader: Reader,
}

// What an attempt reads from a page that loaded and was not blocked.
pub enum Reader {
    Page(ContentMode),
    Serp { engine: SearchEngine, limit: u32 },
}

pub enum Read {
    Text {
        text: String,
        content_type: ContentType,
    },
    Hits(Vec<SearchHit>),
}

pub struct Landed {
    pub read: Read,
    pub final_url: String,
    pub title: String,
    pub status: Option<u16>,
    pub captcha: Option<CaptchaOutcome>,
    pub instance_id: InstanceId,
    pub tab_id: TabId,
    proxy_id: Option<ProxyId>,
}

pub struct Won {
    pub landed: Landed,
    pub build: Build,
    pub proxy: Option<String>,
    pub attempts: Vec<Attempt>,
    pub kept: bool,
}

// Why an attempt did not land: the next browser is tried, unless the chain has to stop.
#[derive(Debug, PartialEq)]
pub enum Miss {
    Blocked(BlockReason),
    Failed { code: String, message: String },
    Stop(Error),
}

impl Miss {
    pub fn failed(code: &str, message: &str) -> Miss {
        Miss::Failed {
            code: code.to_owned(),
            message: capped(message, MAX_MESSAGE_CHARS),
        }
    }
}

impl From<Error> for Miss {
    fn from(error: Error) -> Miss {
        Miss::failed(error.code(), &error.to_string())
    }
}

struct Chain<'a> {
    app: &'a Arc<App>,
    client: &'a CallClient,
    settings: Arc<Settings>,
    profile: Profile,
    proxy: Option<ProxyChoice>,
    req: Request,
    engines: Vec<BuildSource>,
    host: String,
    timeout: Duration,
}

// The Instance of one attempt. Its id arrives once the row exists, so an attempt that ends while
// the launch still waits for Admission stops it too.
struct Launch {
    created: oneshot::Receiver<InstanceId>,
    instance_id: Option<InstanceId>,
}

struct Session {
    app: Arc<App>,
    launch: Option<Launch>,
}

pub async fn run(app: &Arc<App>, client: &CallClient, req: Request) -> Result<Won, Error> {
    let settings = app.settings();
    let timeout_ms = req
        .timeout
        .unwrap_or(settings.fetch.timeout_s.saturating_mul(MS_PER_S));
    if !(1..=MAX_TIMEOUT_MS).contains(&timeout_ms) {
        return Err(invalid(TIMEOUT_FIELD, TIMEOUT_HELP));
    }
    let host = Url::parse(&req.url)
        .ok()
        .and_then(|url| url.host_str().map(str::to_owned))
        .unwrap_or_default();
    let engines = req.engines.clone().unwrap_or_else(|| {
        app.web
            .sites
            .order(&host, settings.fetch.engines.clone(), Instant::now())
    });
    if engines.is_empty() {
        return Err(invalid(ENGINES_FIELD, ENGINES_HELP));
    }

    let profile = fetch_profile(app).await?;
    let proxy = resolve_proxy(app, req.proxy.as_deref()).await?;
    let builds = app.store.run(|c| build::all(c)).await?;
    let chain = Chain {
        app,
        client,
        settings,
        profile,
        proxy,
        req,
        engines,
        host,
        timeout: Duration::from_millis(timeout_ms),
    };

    chain.run(&builds).await
}

impl Chain<'_> {
    async fn run(&self, builds: &[Build]) -> Result<Won, Error> {
        let attempt_timeout = Duration::from_secs(self.settings.fetch.attempt_timeout_s);
        let deadline = Instant::now() + self.timeout;
        let mut attempts = Vec::new();

        for &source in &self.engines {
            if Instant::now() >= deadline {
                break;
            }
            let Some(build) = newest_build(builds, source) else {
                attempts.push(Attempt {
                    engine: source,
                    result: AttemptOutcome::Skipped {
                        reason: NOT_INSTALLED.to_owned(),
                    },
                    ms: 0,
                });
                continue;
            };

            let started = Instant::now();
            let until = deadline.min(started + attempt_timeout);
            let mut session = Session {
                app: Arc::clone(self.app),
                launch: None,
            };
            let landed = time::timeout_at(until, self.attempt(build, until, &mut session))
                .await
                .unwrap_or_else(|_| {
                    Err(Miss::from(Error::Timeout {
                        after_ms: millis(until.saturating_duration_since(started)),
                    }))
                });
            let ms = millis(started.elapsed());

            let result = match landed {
                Ok(landed) => {
                    let another_failed = attempts
                        .iter()
                        .any(|attempt| !matches!(attempt.result, AttemptOutcome::Skipped { .. }));
                    if another_failed {
                        self.app
                            .web
                            .sites
                            .remember(&self.host, source, Instant::now());
                    }

                    attempts.push(Attempt {
                        engine: source,
                        result: AttemptOutcome::Ok,
                        ms,
                    });
                    let proxy = proxy_address(self.app, landed.proxy_id).await?;
                    if self.req.keep {
                        session.disarm();
                    } else {
                        session.finish().await?;
                    }

                    return Ok(Won {
                        landed,
                        build: build.clone(),
                        proxy,
                        attempts,
                        kept: self.req.keep,
                    });
                }
                Err(Miss::Stop(error)) => {
                    session.finish().await?;

                    return Err(error);
                }
                Err(Miss::Blocked(reason)) => AttemptOutcome::Blocked { reason },
                Err(Miss::Failed { code, message }) => AttemptOutcome::Failed { code, message },
            };
            attempts.push(Attempt {
                engine: source,
                result,
                ms,
            });
            // No next browser while this one may still run.
            session.finish().await?;
        }

        Err(exhausted(attempts, Instant::now() >= deadline))
    }

    async fn attempt(
        &self,
        build: &Build,
        until: Instant,
        session: &mut Session,
    ) -> Result<Landed, Miss> {
        let app = self.app;
        let mut own = self.profile.clone();
        own.settings.build = BuildChoice::BuildId(build.id);
        own.settings.proxy = self.proxy.clone();
        if let Some(locale) = &self.req.locale {
            own.settings.locale = Some(locale.clone());
        }

        let (on_created, created) = oneshot::channel();
        session.launch = Some(Launch {
            created,
            instance_id: None,
        });
        let (instance, tab) = app
            .instances
            .launch(
                app,
                LaunchRequest {
                    profile: own,
                    display: None,
                    priority: self.settings.admission.priority,
                    admission: self.settings.admission.default,
                    force: false,
                    on_created: Some(on_created),
                },
            )
            .await?;
        if let Some(launch) = &mut session.launch {
            launch.instance_id = Some(instance.id);
        }
        app.leases
            .acquire_tab(app, self.client, &instance.id, &tab.id)
            .await?;
        let page = app.instances.page(&instance.id, &tab.id).await?;

        // Before the navigation: a download may finish before it returns.
        let mut events = app.events.subscribe();
        let (_, navigated) = app
            .instances
            .navigate(
                &instance.id,
                &tab.id,
                self.req.url.clone(),
                // Some pages never fire load (a request that never ends); the settle below covers
                // late content.
                WaitUntil::Domcontentloaded,
                until.saturating_duration_since(Instant::now()),
            )
            .await?;

        if navigated == Navigated::Download {
            let (download, bytes) = downloaded(app, &mut events, tab.id).await?;
            if !matches!(self.req.reader, Reader::Page(_)) || !pdf::is_pdf(&bytes) {
                return Err(Miss::Stop(invalid(URL_FIELD, DOWNLOAD_HELP)));
            }
            let text = pdf::extract(app, bytes).await?;

            return Ok(Landed {
                read: Read::Text {
                    text,
                    content_type: ContentType::Pdf,
                },
                final_url: self.req.url.clone(),
                title: capped(&download.filename, MAX_TITLE_CHARS),
                status: page.main_response().map(|response| response.status),
                captcha: None,
                instance_id: instance.id,
                tab_id: tab.id,
                proxy_id: instance.proxy_id,
            });
        }
        drop(events);

        // Only a settle: a page that keeps polling still gets read.
        let _ = page
            .wait_for(&WaitCondition::NetworkIdle, NETWORK_IDLE_WAIT)
            .await;
        let wait = Duration::from_secs(self.settings.fetch.challenge_wait_s);
        let call = TabCall {
            instance_id: instance.id,
            tab_id: tab.id,
            profile_id: Some(self.profile.id),
            page: page.clone(),
        };
        // A challenge page often is a captcha (Google /sorry/, Cloudflare Turnstile) or a button to
        // press (Brave's proof of work): it gets its click and solve before it counts as blocked.
        // A captcha widget on a page that shows no block (a login form) is left alone: solving
        // it costs money and changes nothing.
        let cleared = challenge_cleared(&page, wait).await?;
        if !cleared {
            click_challenge(&page).await;
        }
        let blocked_status = status_block(page.main_response().map(|response| response.status));
        let captcha = if cleared && blocked_status.is_none() {
            None
        } else {
            settle_captcha(app, &call, self.settings.fetch.solve_captcha, wait).await?
        };
        if !cleared && !challenge_cleared(&page, wait).await? {
            return Err(Miss::Blocked(BlockReason::Challenge));
        }

        let status = page.main_response().map(|response| response.status);
        if let Some(reason) = status_block(status) {
            return Err(Miss::Blocked(reason));
        }

        let read = match &self.req.reader {
            Reader::Page(mode) => Read::Text {
                text: page.snapshot_main(*mode).await?,
                content_type: ContentType::Page,
            },
            Reader::Serp { engine, limit } => {
                Read::Hits(search::hits(&page, *engine, *limit).await?)
            }
        };
        let metadata = page.metadata().await?;

        Ok(Landed {
            read,
            final_url: metadata.url,
            title: capped(&metadata.title, MAX_TITLE_CHARS),
            status,
            captcha,
            instance_id: instance.id,
            tab_id: tab.id,
            proxy_id: instance.proxy_id,
        })
    }
}

impl Session {
    fn disarm(&mut self) {
        self.launch = None;
    }

    // Its own task: a caller dropped meanwhile must not leave the browser running.
    async fn finish(&mut self) -> Result<(), Error> {
        let Some(launch) = self.launch.take() else {
            return Ok(());
        };
        let app = Arc::clone(&self.app);

        tokio::spawn(async move { cleanup(&app, launch).await })
            .await
            .map_err(internal)?
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        if let Some(launch) = self.launch.take() {
            let app = Arc::clone(&self.app);

            tokio::spawn(async move {
                if let Err(error) = cleanup(&app, launch).await {
                    warn!(%error, "web fetch browser not cleaned up");
                }
            });
        }
    }
}

async fn cleanup(app: &Arc<App>, launch: Launch) -> Result<(), Error> {
    let (instance_id, reason) = match launch.instance_id {
        Some(instance_id) => (instance_id, EndReason::Stop),
        // The launch ended before its row existed when the sender is gone.
        None => match launch.created.await {
            Ok(instance_id) => (instance_id, EndReason::Cancel),
            Err(_) => return Ok(()),
        },
    };

    if let Err(error) = app.instances.stop(app, &instance_id, reason).await {
        let row = app
            .store
            .run(move |c| instance::get(c, &instance_id))
            .await?;
        if !row.state.is_final() {
            return Err(error);
        }
    }

    delete_downloads(app, instance_id).await
}

// After the stop the download service has stored or dropped every file of the Instance.
async fn delete_downloads(app: &Arc<App>, instance_id: InstanceId) -> Result<(), Error> {
    let filter = artifact::Filter {
        kind: Some(ArtifactKind::Download),
        profile_id: None,
        instance_id: Some(instance_id),
    };
    let (found, _) = app
        .store
        .run(move |c| artifact::list(c, &filter, &ListPage::new(Some(DOWNLOADS_PAGE), None)))
        .await?;

    for stored in &found {
        artifacts::delete(app, stored, DELETE_REASON).await?;
    }

    Ok(())
}

// The built-in Profile may have been deleted since: it is made again once.
async fn fetch_profile(app: &Arc<App>) -> Result<Profile, Error> {
    let name = app.settings().fetch.profile.clone();
    let lookup = name.clone();

    let found = match app.store.run(move |c| profile::find(c, &lookup)).await {
        Err(Error::NotFound { .. }) => {
            ensure_builtin_profile(&app.store, name.clone(), FETCH_TEMPLATE, fetch_settings)
                .await?;

            app.store.run(move |c| profile::find(c, &name)).await?
        }
        found => found?,
    };
    check_profile(&found)?;

    Ok(found)
}

fn fetch_settings(settings: &mut ProfileSettings) {
    settings.captcha = Some(CaptchaPolicy::Off);
    settings.block_ads = true;
    settings.dismiss_cookies = true;
    settings.download_max_mb = Some(FETCH_DOWNLOAD_MAX_MB);
    settings
        .prefs
        .insert(PDF_EXTERNAL_PREF.to_owned(), Value::Bool(true));
    settings
        .prefs
        .insert(PDFJS_DISABLED_PREF.to_owned(), Value::Bool(true));
}

// Its data must not outlive a fetch, and the chain alone settles its captchas.
fn check_profile(found: &Profile) -> Result<(), Error> {
    if found.kind != ProfileKind::Ephemeral || found.settings.captcha != Some(CaptchaPolicy::Off) {
        return Err(invalid(
            PROFILE_FIELD,
            &format!("Profile {}: {PROFILE_HELP}", found.name),
        ));
    }

    Ok(())
}

async fn resolve_proxy(app: &Arc<App>, param: Option<&str>) -> Result<Option<ProxyChoice>, Error> {
    let choice = match param {
        None => app.settings().fetch.proxy.clone(),
        Some(PROXY_OFF) => FetchProxy::Off,
        Some(id) => named_proxy(app, id).await?,
    };

    match choice {
        FetchProxy::Off => Ok(None),
        FetchProxy::ProxyId(proxy_id) => Ok(Some(ProxyChoice::ProxyId(proxy_id))),
        FetchProxy::PoolId(pool_id) => Ok(Some(ProxyChoice::PoolId(pool_id))),
        FetchProxy::Auto => {
            let proxies = app.store.run(|c| proxy::all(c)).await?;

            Ok(healthy_choice(&proxies))
        }
    }
}

// Ids alone tell proxies and pools apart only by which table holds them.
async fn named_proxy(app: &Arc<App>, id: &str) -> Result<FetchProxy, Error> {
    let unknown = || invalid(PROXY_FIELD, PROXY_HELP);
    let proxy_id: ProxyId = id.parse().map_err(|_| unknown())?;
    let pool_id: PoolId = id.parse().map_err(|_| unknown())?;

    app.store
        .run(move |c| match proxy::get(c, &proxy_id) {
            Ok(_) => Ok(Some(FetchProxy::ProxyId(proxy_id))),
            Err(Error::NotFound { .. }) => match pool::get(c, &pool_id) {
                Ok(_) => Ok(Some(FetchProxy::PoolId(pool_id))),
                Err(Error::NotFound { .. }) => Ok(None),
                Err(error) => Err(error),
            },
            Err(error) => Err(error),
        })
        .await?
        .ok_or_else(unknown)
}

fn healthy_choice(proxies: &[Proxy]) -> Option<ProxyChoice> {
    let healthy: Vec<&Proxy> = proxies
        .iter()
        .filter(|candidate| candidate.healthy == Some(true))
        .collect();
    if healthy.is_empty() {
        return None;
    }

    healthy
        .get(rand::random_range(0..healthy.len()))
        .map(|picked| ProxyChoice::ProxyId(picked.id))
}

async fn proxy_address(app: &Arc<App>, proxy_id: Option<ProxyId>) -> Result<Option<String>, Error> {
    let Some(proxy_id) = proxy_id else {
        return Ok(None);
    };
    let found = app.store.run(move |c| proxy::get(c, &proxy_id)).await?;

    Ok(Some(format!("{}:{}", found.host, found.port)))
}

// The newest usable Build of the source; of System Builds, one named Chrome first.
fn newest_build(builds: &[Build], source: BuildSource) -> Option<&Build> {
    let usable = |candidate: &&Build| {
        candidate.source == source
            && matches!(
                candidate.state,
                BuildState::Installed | BuildState::Registered
            )
    };
    let chrome = |candidate: &&Build| {
        source != BuildSource::System || candidate.name.to_lowercase().contains(SYSTEM_CHROME)
    };
    let newest = |a: &&Build, b: &&Build| compare_versions(&a.version, &b.version);

    builds
        .iter()
        .filter(usable)
        .filter(chrome)
        .max_by(newest)
        .or_else(|| builds.iter().filter(usable).max_by(newest))
}

fn status_block(status: Option<u16>) -> Option<BlockReason> {
    match status? {
        HTTP_FORBIDDEN => Some(BlockReason::Http403),
        HTTP_TOO_MANY => Some(BlockReason::Http429),
        HTTP_UNAVAILABLE => Some(BlockReason::Http503),
        _ => None,
    }
}

fn captcha_miss(error: Error) -> Miss {
    match error {
        Error::CaptchaFailed
        | Error::Conflict {
            reason: ConflictReason::CaptchaInProgress,
            ..
        } => Miss::Blocked(BlockReason::Captcha),
        Error::CaptchaBudgetExceeded => Miss::Blocked(BlockReason::CaptchaBudget),
        other => Miss::from(other),
    }
}

fn exhausted(attempts: Vec<Attempt>, timed_out: bool) -> Error {
    let skipped = attempts
        .iter()
        .all(|attempt| matches!(attempt.result, AttemptOutcome::Skipped { .. }));
    if skipped && !timed_out {
        return Error::NotFound {
            what: NO_BROWSER.to_owned(),
        };
    }

    Error::WebFetchFailed {
        timed_out,
        attempts,
    }
}

// Errors while the challenge reloads the page mean "not yet".
async fn challenge_cleared(page: &Page, wait: Duration) -> Result<bool, Error> {
    let until = Instant::now() + wait;

    loop {
        match page.evaluate_utility(serp::challenge_script()).await {
            Ok(Value::Bool(false)) => return Ok(true),
            Ok(_) if Instant::now() >= until => return Ok(false),
            Err(error) if Instant::now() >= until => return Err(error),
            _ => time::sleep(POLL).await,
        }
    }
}

// The first visible button a challenge waits for; a click that fails leaves the challenge as it was.
async fn click_challenge(page: &Page) {
    let options = ClickOptions {
        button: MouseButton::Left,
        modifiers: Vec::new(),
        click_count: 1,
    };

    for selector in serp::CHALLENGE_CLICKS {
        let target = Target::Selector((*selector).to_owned());
        if page.selector_visible(&target).await.unwrap_or(false) {
            let _ = page.click(&target, &options, CLICK_TIMEOUT).await;
            return;
        }
    }
}

async fn settle_captcha(
    app: &Arc<App>,
    call: &TabCall,
    solve: bool,
    wait: Duration,
) -> Result<Option<CaptchaOutcome>, Miss> {
    if !solve {
        let found = parse_detected(call.page.evaluate_utility(DETECT_JS).await?)?;

        return match found {
            Some(_) => Err(Miss::Blocked(BlockReason::Captcha)),
            None => Ok(None),
        };
    }

    let navigations = call.page.navigation_count();
    let solved = solve_now(app, call, false, Some(CaptchaPolicy::OnDemand))
        .await
        .map_err(captcha_miss)?;
    let Some((detected, solved_by)) = solved else {
        return Ok(None);
    };
    // A solved captcha either sends the page on or removes its frame.
    let _ = time::timeout(wait, async {
        tokio::select! {
            () = call.page.wait_navigated(navigations) => {}
            () = captcha_gone(&call.page) => {}
        }
    })
    .await;

    Ok(Some(CaptchaOutcome {
        captcha_type: detected.captcha_type,
        solved_by: match solved_by {
            captcha::SolvedBy::Provider => SolvedBy::Provider,
            captcha::SolvedBy::Human => SolvedBy::Human,
        },
    }))
}

async fn captcha_gone(page: &Page) {
    loop {
        if let Ok(found) = page.evaluate_utility(DETECT_JS).await
            && found.is_null()
        {
            return;
        }

        time::sleep(POLL).await;
    }
}

async fn downloaded(
    app: &Arc<App>,
    events: &mut broadcast::Receiver<Arc<Published>>,
    tab_id: TabId,
) -> Result<(Download, Vec<u8>), Miss> {
    loop {
        let published = match events.recv().await {
            Ok(published) => published,
            Err(RecvError::Lagged(_)) => continue,
            Err(RecvError::Closed) => return Err(internal("the event bus closed").into()),
        };
        let event = &published.event;
        let cancelled = match event.kind.as_str() {
            DOWNLOAD_COMPLETED => false,
            DOWNLOAD_CANCELLED => true,
            _ => continue,
        };
        let Ok(download) = serde_json::from_value::<Download>(event.data.clone()) else {
            continue;
        };
        if download.tab_id != tab_id {
            continue;
        }

        if cancelled {
            return Err(match download.reason.as_deref() {
                Some(DOWNLOAD_TOO_LARGE) => Miss::Stop(invalid(URL_FIELD, PDF_TOO_LARGE)),
                reason => Miss::failed(DOWNLOAD_CANCELLED_CODE, reason.unwrap_or_default()),
            });
        }
        let artifact_id = download
            .artifact_id
            .ok_or_else(|| internal("a completed download has no artifact"))?;
        let stored = app
            .store
            .run(move |c| artifact::get(c, &artifact_id))
            .await?;
        let bytes = app
            .storage
            .backend()
            .get_bytes(&stored.location, stored.size_bytes)
            .await?;

        return Ok((download, bytes));
    }
}

fn capped(text: &str, max_chars: usize) -> String {
    text.chars().take(max_chars).collect()
}

fn millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}
