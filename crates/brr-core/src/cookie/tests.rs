use serde_json::json;

use super::{SameSite, from_json, from_netscape, to_netscape};

fn storage_state() -> String {
    json!({
        "cookies": [
            {"name": "sid", "value": "abc", "domain": ".example.com", "path": "/",
             "expires": 1893456000.0, "httpOnly": true, "secure": true, "sameSite": "Strict"},
            {"name": "pref", "value": "dark", "domain": "example.com", "path": "/app",
             "expires": -1, "httpOnly": false, "secure": false, "sameSite": "None"}
        ],
        "origins": []
    })
    .to_string()
}

#[test]
fn storage_state_to_netscape_and_back() {
    let cookies = from_json(&storage_state()).unwrap();
    let netscape = to_netscape(&cookies);
    let back = from_netscape(&netscape).unwrap();

    assert!(netscape.starts_with("# Netscape HTTP Cookie File\n"));
    assert!(netscape.contains("#HttpOnly_.example.com\tTRUE\t/\tTRUE\t1893456000\tsid\tabc\n"));
    assert!(netscape.contains("example.com\tFALSE\t/app\tFALSE\t0\tpref\tdark\n"));
    assert_eq!(back.len(), 2);

    for (original, imported) in cookies.iter().zip(&back) {
        assert_eq!(imported.name, original.name);
        assert_eq!(imported.value, original.value);
        assert_eq!(imported.domain, original.domain);
        assert_eq!(imported.path, original.path);
        assert_eq!(imported.secure, original.secure);
        assert_eq!(imported.http_only, original.http_only);
        assert_eq!(imported.expires, original.expires);
        assert_eq!(imported.same_site, SameSite::Lax);
    }
}
