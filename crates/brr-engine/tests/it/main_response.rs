#![allow(clippy::unwrap_used, clippy::disallowed_macros)]

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::time::Duration;

use brr_core::{Display, InstanceId, TargetId, WaitUntil};
use brr_engine::page::MainResponse;
use brr_engine::{Driver, LaunchSpec};
use tempfile::TempDir;

use crate::{camoufox, chromium};

const NAVIGATE_TIMEOUT: Duration = Duration::from_secs(30);
const POLL_TIMEOUT: Duration = Duration::from_secs(15);
const POLL_INTERVAL: Duration = Duration::from_millis(50);
const OK: u16 = 200;
const HTML: &str = "text/html";
const PASSED_COOKIE: &str = "passed=1";
const OK_PAGE: &str = "/ok";
const FRAMED_PAGE: &str = "/framed";
const CHALLENGE_PAGE: &str = "/challenge";

fn respond(stream: &mut TcpStream, status: &str, headers: &str, body: &str) {
    let _ = write!(
        stream,
        "HTTP/1.1 {status}\r\n{headers}Content-Type: {HTML}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
}

fn handle(mut stream: TcpStream) {
    let mut request = [0_u8; 4096];
    let read = stream.read(&mut request).unwrap_or(0);
    let request = String::from_utf8_lossy(&request[..read]);
    let path = request.split_whitespace().nth(1).unwrap_or("/");

    match path {
        "/redirect" => respond(
            &mut stream,
            "302 Found",
            &format!("Location: {OK_PAGE}\r\n"),
            "",
        ),
        FRAMED_PAGE => respond(
            &mut stream,
            "200 OK",
            "",
            "<title>framed</title><iframe src='/forbidden'></iframe>",
        ),
        "/forbidden" => respond(&mut stream, "403 Forbidden", "", "forbidden"),
        // A challenge: the first visit is refused and its script earns the cookie, then reloads.
        CHALLENGE_PAGE if request.contains(PASSED_COOKIE) => {
            respond(&mut stream, "200 OK", "", "<title>passed</title>")
        }
        CHALLENGE_PAGE => respond(
            &mut stream,
            "403 Forbidden",
            "",
            &format!(
                "<body onload=\"document.cookie = '{PASSED_COOKIE}'; location.reload()\">checking</body>"
            ),
        ),
        _ => respond(&mut stream, "200 OK", "", "<title>ok</title>ok"),
    }
}

fn serve() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            std::thread::spawn(move || handle(stream));
        }
    });

    origin
}

async fn open(driver: &Driver, target_id: &TargetId, url: &str) -> MainResponse {
    driver
        .navigate(target_id, url, WaitUntil::Load, NAVIGATE_TIMEOUT)
        .await
        .unwrap();

    driver.page(target_id).unwrap().main_response().unwrap()
}

async fn reports_the_main_frame_status(spec: LaunchSpec) {
    let launched = Driver::launch(spec).await.unwrap();
    let mut events = launched.events;
    tokio::spawn(async move { while events.recv().await.is_some() {} });
    let (driver, target_id) = (launched.driver, launched.first_target_id);
    let origin = serve();

    let redirected = open(&driver, &target_id, &format!("{origin}/redirect")).await;
    assert_eq!(redirected.status, OK);
    assert_eq!(redirected.url, format!("{origin}{OK_PAGE}"));
    assert_eq!(redirected.mime, HTML);

    let framed = open(&driver, &target_id, &format!("{origin}{FRAMED_PAGE}")).await;
    assert_eq!(framed.status, OK);
    assert_eq!(framed.url, format!("{origin}{FRAMED_PAGE}"));

    let fragment = open(&driver, &target_id, &format!("{origin}{OK_PAGE}#section")).await;
    assert_eq!(fragment.status, OK);

    // The page reloads itself once loaded, so its status is polled until the reload's lands.
    driver
        .navigate(
            &target_id,
            &format!("{origin}{CHALLENGE_PAGE}"),
            WaitUntil::Load,
            NAVIGATE_TIMEOUT,
        )
        .await
        .unwrap();
    let page = driver.page(&target_id).unwrap();
    let reloaded = tokio::time::timeout(POLL_TIMEOUT, async {
        loop {
            if let Some(response) = page.main_response()
                && response.status == OK
            {
                return response;
            }
            tokio::time::sleep(POLL_INTERVAL).await;
        }
    })
    .await
    .expect("the challenge page never reloaded into a 200");
    assert_eq!(reloaded.url, format!("{origin}{CHALLENGE_PAGE}"));

    driver.close().await.unwrap();
}

#[tokio::test]
async fn chromium_reports_the_main_frame_status() {
    let Some(chrome) = chromium::chrome() else {
        return;
    };
    let dir = TempDir::new().unwrap();

    reports_the_main_frame_status(chromium::spec(chrome, dir.path(), InstanceId::new())).await;
}

#[tokio::test]
async fn camoufox_reports_the_main_frame_status() {
    let Some(assets) = camoufox::assets() else {
        return;
    };
    let dir = TempDir::new().unwrap();

    reports_the_main_frame_status(camoufox::spec(assets, dir.path(), Display::Headless, None))
        .await;
}
