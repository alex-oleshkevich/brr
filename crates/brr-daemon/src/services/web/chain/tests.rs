use std::path::PathBuf;

use brr_core::{
    Build, BuildId, BuildSource, BuildState, CaptchaPolicy, ConflictReason, Engine, Error, Profile,
    ProfileId, ProfileKind, ProfileSettings, Proxy, ProxyChoice, ProxyId, ProxyScheme,
    web::{Attempt, AttemptOutcome, BlockReason},
};
use test_case::test_case;

use super::{
    Miss, NO_BROWSER, NOT_INSTALLED, PROFILE_FIELD, captcha_miss, check_profile, exhausted,
    fetch_settings, healthy_choice, newest_build, status_block,
};

const VERSION: &str = "142.0.0.0";
const OLDER_VERSION: &str = "141.9.0.0";
const INSTALL_HINT: &str = "brr build install --source fingerprint_chromium";
const CHROME_NAME: &str = "Google Chrome";
const CHROMIUM_NAME: &str = "Chromium";
const PROXY_HOST: &str = "203.0.113.5";
const PROXY_PORT: u16 = 8080;

fn build_row(source: BuildSource, name: &str, state: BuildState, version: &str) -> Build {
    Build {
        id: BuildId::new(),
        source,
        engine: Engine::Chromium,
        name: name.to_owned(),
        version: version.to_owned(),
        channel: None,
        path: PathBuf::new(),
        state,
        sha256: None,
        size_bytes: 0,
        capabilities: Vec::new(),
        installed_at: None,
        last_referenced_at: None,
    }
}

fn proxy_row(healthy: Option<bool>) -> Proxy {
    Proxy {
        id: ProxyId::new(),
        scheme: ProxyScheme::Http,
        host: PROXY_HOST.to_owned(),
        port: PROXY_PORT,
        username: None,
        password: None,
        healthy,
        exit_ip: None,
        country: None,
        latency_ms: None,
        last_error: None,
        checked_at: None,
    }
}

fn profile_row(kind: ProfileKind, settings: ProfileSettings) -> Profile {
    Profile {
        id: ProfileId::new(),
        name: "fetch".to_owned(),
        kind,
        template_id: None,
        template_name: None,
        settings,
        pinned: false,
        notes: String::new(),
        tags: Vec::new(),
        data_dir: None,
        disk_quota_bytes: None,
        backup_schedule: None,
        backup_keep: 0,
        created_at: 0,
        updated_at: 0,
        capabilities: Vec::new(),
        login_status: None,
        builtin: false,
    }
}

fn attempt(result: AttemptOutcome) -> Attempt {
    Attempt {
        engine: BuildSource::FingerprintChromium,
        result,
        ms: 0,
    }
}

fn skipped() -> Attempt {
    attempt(AttemptOutcome::Skipped {
        reason: NOT_INSTALLED.to_owned(),
    })
}

#[test_case(BuildSource::FingerprintChromium; "fingerprint chromium")]
#[test_case(BuildSource::Camoufox; "camoufox")]
#[test_case(BuildSource::System; "system")]
fn no_usable_build(source: BuildSource) {
    let builds = vec![
        build_row(source, CHROME_NAME, BuildState::Installing, VERSION),
        build_row(source, CHROME_NAME, BuildState::Failed, VERSION),
        build_row(
            BuildSource::Cft,
            CHROME_NAME,
            BuildState::Installed,
            VERSION,
        ),
    ];

    assert!(newest_build(&builds, source).is_none());
}

#[test]
fn newest_installed_build() {
    let builds = vec![
        build_row(
            BuildSource::Camoufox,
            CHROMIUM_NAME,
            BuildState::Installed,
            VERSION,
        ),
        build_row(
            BuildSource::Camoufox,
            CHROMIUM_NAME,
            BuildState::Installed,
            OLDER_VERSION,
        ),
    ];

    let found = newest_build(&builds, BuildSource::Camoufox).unwrap();

    assert_eq!(found.id, builds[0].id);
}

#[test_case(&[CHROMIUM_NAME, CHROME_NAME, CHROMIUM_NAME], 1; "chrome first")]
#[test_case(&[CHROMIUM_NAME, CHROMIUM_NAME], 1; "any system build")]
fn system_prefers_chrome(names: &[&str], expected: usize) {
    let builds: Vec<Build> = names
        .iter()
        .map(|name| build_row(BuildSource::System, name, BuildState::Registered, VERSION))
        .collect();

    let found = newest_build(&builds, BuildSource::System).unwrap();

    assert_eq!(found.id, builds[expected].id);
}

#[test]
fn every_source_skipped_is_not_found() {
    let error = exhausted(vec![skipped(), skipped(), skipped()], false);

    assert_eq!(
        error,
        Error::NotFound {
            what: NO_BROWSER.to_owned()
        }
    );
    assert!(error.to_string().contains(INSTALL_HINT));
}

#[test_case(false; "blocked everywhere")]
#[test_case(true; "out of time")]
fn failed_chain(timed_out: bool) {
    let attempts = vec![
        attempt(AttemptOutcome::Blocked {
            reason: BlockReason::Http403,
        }),
        skipped(),
    ];

    let error = exhausted(attempts.clone(), timed_out);

    assert_eq!(
        error,
        Error::WebFetchFailed {
            timed_out,
            attempts
        }
    );
}

#[test]
fn auto_proxy_picks_a_healthy_one() {
    let proxies = vec![
        proxy_row(Some(false)),
        proxy_row(Some(true)),
        proxy_row(None),
    ];

    let picked = healthy_choice(&proxies);

    assert_eq!(picked, Some(ProxyChoice::ProxyId(proxies[1].id)));
}

#[test]
fn auto_proxy_without_healthy_is_direct() {
    let proxies = vec![proxy_row(Some(false)), proxy_row(None)];

    assert_eq!(healthy_choice(&proxies), None);
}

#[test_case(Error::CaptchaFailed, Miss::Blocked(BlockReason::Captcha); "failed solve")]
#[test_case(
    Error::Conflict { reason: ConflictReason::CaptchaInProgress, detail: None },
    Miss::Blocked(BlockReason::Captcha);
    "solve in progress"
)]
#[test_case(Error::CaptchaBudgetExceeded, Miss::Blocked(BlockReason::CaptchaBudget); "budget")]
#[test_case(
    Error::Timeout { after_ms: 5 },
    Miss::failed("Timeout", &Error::Timeout { after_ms: 5 }.to_string());
    "other error"
)]
fn captcha_outcome(error: Error, expected: Miss) {
    assert_eq!(captcha_miss(error), expected);
}

#[test_case(Some(403), Some(BlockReason::Http403); "forbidden")]
#[test_case(Some(429), Some(BlockReason::Http429); "too many requests")]
#[test_case(Some(503), Some(BlockReason::Http503); "unavailable")]
#[test_case(Some(200), None; "ok")]
#[test_case(Some(404), None; "not found")]
#[test_case(None, None; "no response")]
fn status_blocks(status: Option<u16>, expected: Option<BlockReason>) {
    assert_eq!(status_block(status), expected);
}

fn fetch_profile_settings() -> ProfileSettings {
    let mut settings = ProfileSettings::default();
    fetch_settings(&mut settings);

    settings
}

#[test]
fn built_in_fetch_profile_passes() {
    let found = profile_row(ProfileKind::Ephemeral, fetch_profile_settings());

    assert!(check_profile(&found).is_ok());
}

#[test_case(ProfileKind::Persistent, Some(CaptchaPolicy::Off); "persistent")]
#[test_case(ProfileKind::Ephemeral, Some(CaptchaPolicy::Auto); "captcha auto")]
#[test_case(ProfileKind::Ephemeral, None; "captcha from the default")]
fn fetch_profile_guard(kind: ProfileKind, captcha: Option<CaptchaPolicy>) {
    let mut settings = fetch_profile_settings();
    settings.captcha = captcha;
    let found = profile_row(kind, settings);

    let error = check_profile(&found).unwrap_err();

    assert!(matches!(error, Error::InvalidArgument { field, .. } if field == PROFILE_FIELD));
}
