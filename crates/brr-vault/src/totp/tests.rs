use brr_core::Error;

use super::{totp_check, totp_code};

const SECRET: &str = "JBSWY3DPEHPK3PXP";

const CODE_8: &str = "41996554";

#[test]
fn uri_params_win() {
    let uri = format!("otpauth://totp/x?secret={SECRET}&digits=8");
    let code = totp_code(&uri, 59).expect("code");

    assert_eq!(code.expose(), CODE_8);
    assert_eq!(code.expose().len(), 8);
}

#[test]
fn rejects_garbage() {
    for input in [
        "not base32!",
        "",
        "   ",
        "A",
        "otpauth://totp/x?secret=",
        "otpauth://totp/x",
        "otpauth://hotp/x?secret=JBSWY3DPEHPK3PXP",
        "otpauth://totp/x?secret=JBSWY3DPEHPK3PXP&digits=12",
    ] {
        let err = totp_check(input).expect_err(input);

        let Error::InvalidArgument { field, message } = err else {
            panic!("wrong error for {input}");
        };
        assert_eq!(field, "totp");
        assert!(input.trim().is_empty() || !message.contains(input));
    }
}
