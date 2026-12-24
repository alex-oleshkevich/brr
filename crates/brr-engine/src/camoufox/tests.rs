use serde_json::{Value, json};
use test_case::test_case;

use super::network::translate as translate_network;
use super::session::translate;

#[test]
fn context_events_become_cdp_contexts() {
    let created = json!({
        "executionContextId": "id-7",
        "auxData": { "frameId": "mainframe-9", "name": "__brr_utility__" },
    });

    let (method, params) = translate("Runtime.executionContextCreated", &created).unwrap();

    assert_eq!(method, "Runtime.executionContextCreated");
    assert_eq!(params["context"]["id"], 7);
    assert_eq!(params["context"]["name"], "__brr_utility__");
    assert_eq!(params["context"]["auxData"]["frameId"], "mainframe-9");
    assert_eq!(params["context"]["auxData"]["isDefault"], false);
}

#[test]
fn requests_become_cdp_requests_with_header_maps() {
    let sent = json!({
        "requestId": "r1",
        "url": "http://a/x.png",
        "method": "GET",
        "cause": "TYPE_IMAGE",
        "headers": [{ "name": "Accept", "value": "a" }, { "name": "Accept", "value": "b" }],
    });

    let (method, params) = translate_network("Network.requestWillBeSent", &sent).unwrap();

    assert_eq!(method, "Network.requestWillBeSent");
    assert_eq!(params["type"], "Image");
    assert_eq!(params["request"]["headers"]["Accept"], "a, b");
}

#[test_case("TYPE_DOCUMENT", json!("main"))]
#[test_case("TYPE_SUBDOCUMENT", Value::Null)]
#[test_case("TYPE_IMAGE", Value::Null)]
fn only_top_level_documents_keep_their_frame_id(cause: &str, expected: Value) {
    let sent = json!({
        "requestId": "r2",
        "frameId": "main",
        "redirectedFrom": "r1",
        "url": "http://a/",
        "method": "GET",
        "cause": cause,
        "headers": [],
    });

    let (_, params) = translate_network("Network.requestWillBeSent", &sent).unwrap();

    assert_eq!(params["frameId"], expected);
    assert_eq!(params["redirectedFrom"], "r1");
}

#[test]
fn failures_and_errors_map_to_their_cdp_events() {
    let failed = json!({ "requestId": "r1", "errorCode": "blockedbyclient" });
    let (method, params) = translate_network("Network.requestFailed", &failed).unwrap();
    assert_eq!(method, "Network.loadingFailed");
    assert_eq!(params["errorText"], "blockedbyclient");

    let thrown = json!({ "message": "boom", "location": { "url": "u", "lineNumber": 1 } });
    let (method, params) = translate_network("Page.uncaughtError", &thrown).unwrap();
    assert_eq!(method, "Runtime.exceptionThrown");
    assert_eq!(
        params["exceptionDetails"]["exception"]["description"],
        "boom"
    );
}
