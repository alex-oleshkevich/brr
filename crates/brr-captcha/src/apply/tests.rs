use brr_core::{CaptchaType, Secret};
use serde_json::Value;
use test_case::test_case;

use super::{APPLY_JS, apply_js};
use crate::{detect::Detected, provider::Solution};

const HOSTILE_TOKEN: &str = "x\";alert(1);'\\</script>";

fn detected(captcha_type: CaptchaType, geetest_version: Option<u8>) -> Detected {
    Detected {
        captcha_type,
        sitekey: None,
        action: None,
        data_s: None,
        enterprise: false,
        invisible: false,
        api_subdomain: None,
        gt: None,
        challenge: None,
        geetest_version,
        image_selector: None,
        input_selector: None,
        captcha_url: None,
        user_agent: None,
    }
}

fn payload(script: &str) -> Value {
    let call = script.strip_prefix(APPLY_JS.trim_end()).unwrap();
    serde_json::from_str(call.strip_prefix('(').unwrap().strip_suffix(')').unwrap()).unwrap()
}

#[test_case(CaptchaType::RecaptchaV2, "recaptcha_v2")]
#[test_case(CaptchaType::RecaptchaV3, "recaptcha_v3")]
#[test_case(CaptchaType::Hcaptcha, "hcaptcha")]
#[test_case(CaptchaType::Turnstile, "turnstile")]
#[test_case(CaptchaType::Funcaptcha, "funcaptcha")]
#[test_case(CaptchaType::Datadome, "datadome")]
fn token_is_escaped(captcha_type: CaptchaType, name: &str) {
    let script = apply_js(
        &detected(captcha_type, None),
        &Solution::Token(Secret::new(HOSTILE_TOKEN)),
    )
    .unwrap();

    let payload = payload(&script);

    assert_eq!(payload["token"], HOSTILE_TOKEN);
    assert_eq!(payload["type"], name);
}
