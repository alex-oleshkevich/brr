use std::path::PathBuf;

use brr_core::{
    CaptchaResult, CaptchaSolve, CaptchaSolveId, CaptchaType, Engine, Error, Event, Extension,
    ExtensionId, ExtensionSource, ExtensionVersion, Subject, SubjectType,
};
use brr_store::{Store, captcha_solve, event, extension, retention};
use serde_json::json;

#[tokio::test]
async fn events_by_age() -> Result<(), Error> {
    let store = Store::open_in_memory()?;

    store
        .run(|c| {
            for (seq, ts) in [(1, 30), (2, 10), (3, 20)] {
                event::insert(
                    c,
                    &Event {
                        seq,
                        ts,
                        kind: "instance.state".to_string(),
                        subject: Subject {
                            kind: SubjectType::Instance,
                            id: "x".to_string(),
                        },
                        actor_client_id: None,
                        data: json!({}),
                    },
                )?;
            }

            assert_eq!(retention::events_before(c, 25)?, 2);
            assert_eq!(retention::delete_events_before(c, 25)?, 2);
            assert_eq!(retention::events_before(c, 100)?, 1);
            assert_eq!(retention::captcha_solves_before(c, 100)?, 0);

            Ok(())
        })
        .await
}

#[tokio::test]
async fn retention_extension_dirs_and_captcha_delete() -> Result<(), Error> {
    let store = Store::open_in_memory()?;

    store
        .run(|c| {
            let ext = Extension {
                id: ExtensionId::new(),
                engine: Engine::Chromium,
                source: ExtensionSource::Cws,
                source_ref: "abc".to_string(),
                name: "abc".to_string(),
                versions: Vec::new(),
            };
            extension::insert(c, &ext)?;

            for v in ["1.0.0", "2.0.0"] {
                let version = ExtensionVersion {
                    version: v.to_string(),
                    path: PathBuf::from(format!("/ext/{v}")),
                    size_bytes: 10,
                    fetched_at: 0,
                    last_referenced_at: None,
                };
                extension::add_version(c, &ext.id, &version)?;
            }

            assert_eq!(
                retention::extension_dirs(c)?,
                vec![
                    (ext.id, "abc".to_string(), PathBuf::from("/ext/1.0.0")),
                    (ext.id, "abc".to_string(), PathBuf::from("/ext/2.0.0")),
                ]
            );

            for ts in [10, 20, 30] {
                captcha_solve::insert(
                    c,
                    &CaptchaSolve {
                        id: CaptchaSolveId::new(),
                        ts,
                        profile_id: None,
                        tab_id: None,
                        site: "https://example.com".to_string(),
                        captcha_type: CaptchaType::Turnstile,
                        provider: "2captcha".to_string(),
                        cost_usd_micros: 1,
                        duration_ms: 5,
                        result: CaptchaResult::Solved,
                        error: None,
                    },
                )?;
            }

            assert_eq!(retention::captcha_solves_before(c, 25)?, 2);
            assert_eq!(retention::delete_captcha_solves_before(c, 25)?, 2);
            assert_eq!(captcha_solve::spent_since(c, 0)?, (1, 1));

            Ok(())
        })
        .await
}
