use brr_core::{
    CaptchaResult, CaptchaSolve, CaptchaSolveId, CaptchaType, CredentialId, CredentialSelectors,
    CredentialSource, Error, LoginCheck, LoginCheckId, LoginStatus, Page, Profile, ProfileId,
    ProfileKind, ProfileSettings,
};
use brr_store::{
    Connection, Store, captcha_solve, credential, credential::CredentialRow, login_check, profile,
};
use tempfile::TempDir;

const NOW: i64 = 1_700_000_000_000;

#[allow(clippy::unwrap_used)]
fn open() -> (TempDir, Store) {
    let dir = TempDir::new().unwrap();
    let store = Store::open(&dir.path().join("brr.db")).unwrap();

    (dir, store)
}

fn run<T: Send + 'static>(
    store: &Store,
    f: impl FnOnce(&mut Connection) -> Result<T, Error> + Send + 'static,
) -> Result<T, Error> {
    tokio::runtime::Builder::new_current_thread()
        .build()
        .map_err(|e| Error::Internal {
            message: e.to_string(),
        })?
        .block_on(store.run(f))
}

fn profile_named(name: &str) -> Profile {
    Profile {
        id: ProfileId::new(),
        name: name.to_string(),
        kind: ProfileKind::Persistent,
        template_id: None,
        template_name: None,
        settings: ProfileSettings::default(),
        pinned: false,
        notes: String::new(),
        tags: Vec::new(),
        data_dir: None,
        disk_quota_bytes: None,
        backup_schedule: None,
        backup_keep: 7,
        created_at: NOW,
        updated_at: NOW,
        capabilities: Vec::new(),
        login_status: None,
        builtin: false,
    }
}

fn credential_at(site: &str) -> CredentialRow {
    CredentialRow {
        id: CredentialId::new(),
        site: site.to_string(),
        login_url: None,
        username_enc: Some(b"user-secret".to_vec()),
        password_enc: Some(b"hunter2-sealed".to_vec()),
        totp_enc: None,
        notes_enc: None,
        selectors: CredentialSelectors::default(),
        created_at: NOW,
        updated_at: NOW,
        source: CredentialSource::Local,
        bitwarden_item_id: None,
    }
}

fn check_for(profile_id: &ProfileId, site: &str, status: LoginStatus) -> LoginCheck {
    LoginCheck {
        id: LoginCheckId::new(),
        profile_id: *profile_id,
        site: site.to_string(),
        url: format!("https://{site}/"),
        expect_selector: None,
        expect_text: None,
        credential_id: None,
        auto_relogin: false,
        last_status: status,
        last_checked_at: None,
    }
}

fn solve_at(ts: i64, cost: u64) -> CaptchaSolve {
    CaptchaSolve {
        id: CaptchaSolveId::new(),
        ts,
        profile_id: None,
        tab_id: None,
        site: "https://example.com".to_string(),
        captcha_type: CaptchaType::Turnstile,
        provider: "2captcha".to_string(),
        cost_usd_micros: cost,
        duration_ms: 5,
        result: CaptchaResult::Solved,
        error: None,
    }
}

#[test]
fn credential_links() {
    let (_dir, store) = open();

    run(&store, |c| {
        let (a, b) = (profile_named("a"), profile_named("b"));
        profile::insert(c, &a)?;
        profile::insert(c, &b)?;

        let cred = credential_at("example.com");
        credential::insert(c, &cred)?;
        let tx = c.transaction().map_err(|e| Error::Internal {
            message: e.to_string(),
        })?;
        credential::set_profiles(&tx, &cred.id, &[a.id, b.id])?;
        tx.commit().map_err(|e| Error::Internal {
            message: e.to_string(),
        })?;

        let mut check = check_for(&a.id, "example.com", LoginStatus::Ok);
        check.credential_id = Some(cred.id);
        login_check::insert(c, &check)?;

        credential::set_profiles(c, &cred.id, &[b.id])?;
        assert_eq!(credential::profiles(c, &cred.id)?, vec![b.id]);
        assert!(!credential::is_linked(c, &cred.id, &a.id)?);
        assert!(credential::is_linked(c, &cred.id, &b.id)?);

        credential::delete(c, &cred.id)?;
        assert!(credential::profiles(c, &cred.id)?.is_empty());
        assert_eq!(login_check::get(c, &check.id)?.credential_id, None);
        assert!(matches!(
            credential::get(c, &cred.id),
            Err(Error::NotFound { .. })
        ));

        Ok(())
    })
    .expect("credential links");
}

#[test]
fn credential_row_debug() {
    let row = credential_at("example.com");
    let printed = format!("{row:?}");

    assert!(printed.contains(&format!("{:?}", row.id)));
    assert!(printed.contains("example.com"));
    assert!(!printed.contains("hunter2"));
    // The sealed bytes as a list ("h", "u"); a bare "104" could appear inside the random id.
    assert!(!printed.contains("104, 117"));
}

#[test]
fn captcha_spend_and_paging() {
    let (_dir, store) = open();

    run(&store, |c| {
        for (ts, cost) in [(10, 1000), (20, 2000), (30, 3000)] {
            captcha_solve::insert(c, &solve_at(ts, cost))?;
        }

        assert_eq!(captcha_solve::spent_since(c, 15)?, (5000, 2));

        let (first, cursor) = captcha_solve::list(c, None, &Page::new(Some(2), None))?;
        assert_eq!(first.iter().map(|s| s.ts).collect::<Vec<_>>(), [30, 20]);

        let (rest, cursor) = captcha_solve::list(c, None, &Page::new(Some(2), cursor))?;
        assert_eq!(rest.iter().map(|s| s.ts).collect::<Vec<_>>(), [10]);
        assert_eq!(cursor, None);

        Ok(())
    })
    .expect("captcha spend");
}

#[test]
fn credential_paging_with_duplicate_site() {
    let (_dir, store) = open();

    run(&store, |c| {
        let mut rows = [
            credential_at("a.com"),
            credential_at("a.com"),
            credential_at("a.com"),
        ];
        rows.sort_by_key(|r| r.id);

        for row in &rows {
            credential::insert(c, row)?;
        }

        let mut seen = Vec::new();
        let mut cursor = None;

        loop {
            let (page, next) = credential::list(c, &Page::new(Some(1), cursor))?;
            seen.extend(page.iter().map(|r| r.id));
            cursor = next;

            if cursor.is_none() {
                break;
            }
        }

        assert_eq!(seen, rows.map(|r| r.id));

        Ok(())
    })
    .expect("duplicate site paging");
}
