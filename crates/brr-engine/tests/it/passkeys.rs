use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::Duration;

use base64::{Engine, engine::general_purpose::STANDARD};
use brr_core::{InstanceId, Passkey, WaitUntil};
use brr_engine::Driver;
use tempfile::TempDir;

use crate::chromium::{chrome, spec};

const NAVIGATE_TIMEOUT: Duration = Duration::from_secs(10);
const EVAL_TIMEOUT: Duration = Duration::from_secs(10);
const RP_ID: &str = "localhost";
const CREDENTIAL_ID: [u8; 16] = [
    0x6f, 0x1b, 0x9e, 0x3c, 0x2a, 0x4d, 0x4e, 0x8f, 0x9b, 0x7a, 0x1c, 0x2d, 0x3e, 0x4f, 0x5a, 0x6b,
];
const USER_HANDLE: [u8; 8] = [1, 2, 3, 4, 5, 6, 7, 8];
// Throwaway P-256 key as PKCS#8 DER; it signs nothing but this test.
const PRIVATE_KEY: &str = concat!(
    "MIGHAgEAMBMGByqGSM49AgEGCCqGSM49AwEHBG0wawIBAQQgChf26Vkyv8MgqUtJII9wrMLOb184efCj",
    "w8QJcF2gduKhRANCAATTRTJzvKQWxz7apm8WHELJsYCV9Zzu5cPdfzve5fuT2gY+mmiMglCTp6flxNjC",
    "8c8xAzsjaaSB+qSpAlM/Cayf",
);
const SIGN_IN_PAGE: &str = "<!doctype html><title>sign in</title>";
// Returns the id of the credential that signed, base64, or the error the page saw.
const SIGN_IN_SCRIPT: &str = "(async () => {
  const id = Uint8Array.from(atob('CREDENTIAL_ID'), (c) => c.charCodeAt(0));
  try {
    const credential = await navigator.credentials.get({ publicKey: {
      challenge: new Uint8Array(32),
      rpId: 'localhost',
      allowCredentials: [{ type: 'public-key', id }],
      userVerification: 'preferred',
      timeout: 5000,
    } });
    return btoa(String.fromCharCode(...new Uint8Array(credential.rawId)));
  } catch (error) {
    return `${error.name}: ${error.message}`;
  }
})()";

fn serve_sign_in_page() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let mut request = [0_u8; 4096];
            let _ = stream.read(&mut request);
            let _ = write!(
                stream,
                "HTTP/1.1 200 OK\r\nContent-Type: text/html\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{SIGN_IN_PAGE}",
                SIGN_IN_PAGE.len()
            );
        }
    });

    format!("http://{RP_ID}:{port}/")
}

#[tokio::test]
async fn passkey_signs_in_without_a_prompt() {
    let Some(chrome) = chrome() else { return };
    let dir = TempDir::new().unwrap();
    let mut spec = spec(chrome, dir.path(), InstanceId::new());
    spec.passkeys = vec![Passkey {
        credential_id: CREDENTIAL_ID.to_vec(),
        rp_id: RP_ID.to_owned(),
        user_handle: Some(USER_HANDLE.to_vec()),
        user_name: None,
        private_key: STANDARD.decode(PRIVATE_KEY).unwrap().into(),
        counter: 0,
    }];
    let launched = Driver::launch(spec).await.unwrap();
    let mut events = launched.events;
    tokio::spawn(async move { while events.recv().await.is_some() {} });
    let target_id = launched.first_target_id;
    let url = serve_sign_in_page();

    launched
        .driver
        .navigate(&target_id, &url, WaitUntil::Load, NAVIGATE_TIMEOUT)
        .await
        .unwrap();
    launched.driver.activate_tab(&target_id).await.unwrap();
    let script = SIGN_IN_SCRIPT.replace("CREDENTIAL_ID", &STANDARD.encode(CREDENTIAL_ID));
    let signed = launched
        .driver
        .page(&target_id)
        .unwrap()
        .evaluate(&script, EVAL_TIMEOUT)
        .await
        .unwrap();

    assert_eq!(signed, STANDARD.encode(CREDENTIAL_ID));
    launched.driver.close().await.unwrap();
}
