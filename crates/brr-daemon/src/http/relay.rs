use std::sync::Arc;

use axum::{
    Router,
    extract::{State, WebSocketUpgrade, ws::rejection::WebSocketUpgradeRejection},
    http::{HeaderMap, StatusCode, header::ORIGIN},
    response::{IntoResponse, Response},
    routing::get,
};
use brr_core::Error;
use brr_proto::MAX_MESSAGE_BYTES;

use super::ops::ApiError;
use crate::{app::App, services::relay::Relay};

pub const RELAY_PATH: &str = "/v1/extension-relay";
const EXTENSION_ORIGINS: [&str; 2] = ["chrome-extension://", "moz-extension://"];
const CHROME_EXTENSION_ORIGIN: &str = "chrome-extension://";

pub fn routes() -> Router<Arc<App>> {
    Router::new().route(RELAY_PATH, get(upgrade))
}

// A web page can open this socket too, but it cannot forge an extension Origin, so only the
// companion becomes a browser to the agent (ADR 0007). The gate pins the id on a keyed TCP listener.
fn from_extension(headers: &HeaderMap) -> bool {
    origin(headers).is_some_and(|origin| {
        EXTENSION_ORIGINS
            .iter()
            .any(|prefix| origin.starts_with(prefix))
    })
}

// Over TCP with an operator key, only the companion with the configured id may connect.
pub fn pinned(headers: &HeaderMap, extension_id: Option<&str>) -> bool {
    let (Some(origin), Some(extension_id)) = (origin(headers), extension_id) else {
        return false;
    };

    origin
        .strip_prefix(CHROME_EXTENSION_ORIGIN)
        .is_some_and(|id| id == extension_id)
}

fn origin(headers: &HeaderMap) -> Option<&str> {
    headers.get(ORIGIN)?.to_str().ok()
}

async fn upgrade(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    socket: Result<WebSocketUpgrade, WebSocketUpgradeRejection>,
) -> Result<Response, ApiError> {
    if !from_extension(&headers) {
        return Ok((
            StatusCode::FORBIDDEN,
            "only the brr companion extension may connect to the relay",
        )
            .into_response());
    }
    let socket = socket.map_err(|_| Error::InvalidArgument {
        field: "upgrade".to_string(),
        message: "this route speaks WebSocket; the brr companion extension connects here"
            .to_string(),
    })?;

    Ok(socket
        .max_message_size(MAX_MESSAGE_BYTES)
        .max_frame_size(MAX_MESSAGE_BYTES)
        .on_upgrade(move |socket| Relay::serve(app, socket)))
}
