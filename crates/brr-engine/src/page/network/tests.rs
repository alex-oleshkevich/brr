use brr_cdp::SessionId;
use serde_json::{Value, json};

use super::{MainResponse, Network, Ring, cookie_matches};
use brr_core::{Cookie, SameSite};

const URL: &str = "https://example.test/a.js";
const REQUEST_ID: &str = "1.1";
const WALL_TIME: f64 = 1_700_000_000.5;
const MAIN_FRAME: &str = "main";
const CHILD_FRAME: &str = "child";
const PAGE_URL: &str = "https://example.test/page";
const FINAL_URL: &str = "https://example.test/final";
const HTML: &str = "text/html";

fn session() -> SessionId {
    SessionId("s1".to_owned())
}

fn started(request_id: &str, redirect: Option<Value>) -> Value {
    let mut params = json!({
        "requestId": request_id,
        "timestamp": 10.0,
        "wallTime": WALL_TIME,
        "type": "Script",
        "request": { "url": URL, "method": "GET", "headers": { "accept": "*/*" } },
    });
    if let Some(redirect) = redirect {
        params["redirectResponse"] = redirect;
    }

    params
}

fn response(status: u16) -> Value {
    json!({
        "status": status,
        "statusText": "OK",
        "headers": { "content-type": "text/javascript" },
        "mimeType": "text/javascript",
        "protocol": "h2",
        "timing": { "requestTime": 10.0, "sendStart": 1.0, "sendEnd": 2.0, "receiveHeadersEnd": 12.0 },
    })
}

fn apply(network: &mut Network, method: &str, params: &Value) {
    network.apply(&session(), method, params, |frame_id| {
        frame_id == MAIN_FRAME
    });
}

fn document(
    request_id: &str,
    url: &str,
    frame_id: Option<&str>,
    redirected_from: Option<&str>,
) -> Value {
    let mut params = started(request_id, None);
    params["type"] = json!("Document");
    params["request"]["url"] = json!(url);
    params["frameId"] = json!(frame_id);
    params["redirectedFrom"] = json!(redirected_from);

    params
}

fn respond(network: &mut Network, request_id: &str, status: u16) {
    let mut payload = response(status);
    payload["mimeType"] = json!(HTML);
    apply(
        network,
        "Network.responseReceived",
        &json!({ "requestId": request_id, "response": payload }),
    );
}

fn main_response(url: &str, status: u16) -> Option<MainResponse> {
    Some(MainResponse {
        url: url.to_owned(),
        status,
        mime: HTML.to_owned(),
    })
}

#[test]
fn ring_keeps_the_newest_in_order() {
    let mut ring = Ring::new(3);
    for item in 0..5 {
        ring.push(item);
    }

    assert_eq!(ring.items, [2, 3, 4]);
}

#[test]
fn redirect_starts_a_new_entry_and_closes_the_old() {
    let mut network = Network::new(10, 10);
    apply(
        &mut network,
        "Network.requestWillBeSent",
        &started(REQUEST_ID, None),
    );
    apply(
        &mut network,
        "Network.requestWillBeSent",
        &started(REQUEST_ID, Some(response(302))),
    );

    let log = network.network_log();
    assert_eq!(log.len(), 2);
    assert_eq!(log[0].status, Some(302));
    assert_eq!(log[1].status, None);
}

#[test]
fn in_flight_requests_gate_idle() {
    let mut network = Network::new(10, 10);
    let quiet = std::time::Duration::ZERO;
    assert!(network.idle(quiet));

    apply(
        &mut network,
        "Network.requestWillBeSent",
        &started(REQUEST_ID, None),
    );
    assert!(!network.idle(quiet));

    network.session_detached(&session());
    assert!(network.idle(quiet));
}

fn cookie(domain: &str, path: &str) -> Cookie {
    Cookie {
        name: "k".to_owned(),
        value: "v".to_owned(),
        domain: domain.to_owned(),
        path: path.to_owned(),
        expires: -1.0,
        http_only: false,
        secure: false,
        same_site: SameSite::Lax,
    }
}

#[test]
fn cookies_match_urls_by_domain_and_path() {
    assert!(cookie_matches(
        &cookie("example.test", "/"),
        "https://example.test/a?x=1"
    ));
    assert!(cookie_matches(
        &cookie(".example.test", "/a"),
        "https://www.example.test:8080/a/b"
    ));
    assert!(!cookie_matches(
        &cookie("example.test", "/b"),
        "https://example.test/a"
    ));
    assert!(!cookie_matches(
        &cookie("example.test", "/"),
        "https://badexample.test/"
    ));
    assert!(!cookie_matches(&cookie("example.test", "/"), "not a url"));
}

#[test]
fn main_response_ends_at_the_last_redirect_hop() {
    let mut network = Network::new(10, 10);
    apply(
        &mut network,
        "Network.requestWillBeSent",
        &document(REQUEST_ID, PAGE_URL, Some(MAIN_FRAME), None),
    );
    let mut hop = document(REQUEST_ID, FINAL_URL, Some(MAIN_FRAME), None);
    hop["redirectResponse"] = response(302);
    apply(&mut network, "Network.requestWillBeSent", &hop);
    respond(&mut network, REQUEST_ID, 200);

    assert_eq!(network.main_response, main_response(FINAL_URL, 200));
}

#[test]
fn main_response_follows_redirect_hops_without_a_frame_id() {
    let mut network = Network::new(10, 10);
    apply(
        &mut network,
        "Network.requestWillBeSent",
        &document("r1", PAGE_URL, Some(MAIN_FRAME), None),
    );
    respond(&mut network, "r1", 302);
    apply(
        &mut network,
        "Network.requestWillBeSent",
        &document("r1-redirect1", FINAL_URL, None, Some("r1")),
    );
    respond(&mut network, "r1-redirect1", 200);

    assert_eq!(network.main_response, main_response(FINAL_URL, 200));
}

#[test]
fn iframe_documents_leave_the_main_response_alone() {
    let mut network = Network::new(10, 10);
    apply(
        &mut network,
        "Network.requestWillBeSent",
        &document("r1", PAGE_URL, Some(MAIN_FRAME), None),
    );
    respond(&mut network, "r1", 200);
    apply(
        &mut network,
        "Network.requestWillBeSent",
        &document("r2", FINAL_URL, Some(CHILD_FRAME), None),
    );
    respond(&mut network, "r2", 403);

    assert_eq!(network.main_response, main_response(PAGE_URL, 200));
}

#[test]
fn a_new_main_frame_navigation_replaces_the_main_response() {
    let mut network = Network::new(10, 10);
    apply(
        &mut network,
        "Network.requestWillBeSent",
        &document("r1", PAGE_URL, Some(MAIN_FRAME), None),
    );
    respond(&mut network, "r1", 403);

    apply(
        &mut network,
        "Network.requestWillBeSent",
        &document("r2", PAGE_URL, Some(MAIN_FRAME), None),
    );
    assert_eq!(network.main_response, None);

    respond(&mut network, "r2", 200);
    assert_eq!(network.main_response, main_response(PAGE_URL, 200));
}
