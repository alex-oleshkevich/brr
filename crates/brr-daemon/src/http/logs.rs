use std::{path::Path, sync::Arc};

use axum::{
    Router,
    body::Body,
    extract::{Path as UrlPath, State},
    http::{
        HeaderValue,
        header::{CONTENT_DISPOSITION, CONTENT_TYPE, X_CONTENT_TYPE_OPTIONS},
    },
    response::Response,
    routing::get,
};
use brr_core::{Error, InstanceId};

use super::ops::ApiError;
use crate::{app::App, internal, services::logs, wire::file_chunks};

const TEXT_PLAIN: &str = "text/plain; charset=utf-8";
const NOSNIFF: &str = "nosniff";
const DAEMON_LOG_NAME: &str = "brr-daemon.log";

// The whole file as it is on disk; its text is the browser's own and reaches no terminal here.
pub fn routes() -> Router<Arc<App>> {
    Router::new()
        .route("/v1/instances/{instance_id}/log/raw", get(instance_log))
        .route("/v1/system/log/raw", get(daemon_log))
}

async fn instance_log(
    State(app): State<Arc<App>>,
    UrlPath(instance_id): UrlPath<InstanceId>,
) -> Result<Response, ApiError> {
    let path = logs::of_instance(&app, instance_id).await?;

    Ok(download(&path, &format!("{instance_id}.log")).await?)
}

async fn daemon_log(State(app): State<Arc<App>>) -> Result<Response, ApiError> {
    Ok(download(&app.paths.daemon_log(), DAEMON_LOG_NAME).await?)
}

async fn download(path: &Path, filename: &str) -> Result<Response, Error> {
    let file = logs::open(path).await?;
    let disposition =
        HeaderValue::from_str(&format!("attachment; filename=\"{filename}\"")).map_err(internal)?;

    let mut response = Response::new(Body::from_stream(file_chunks(file, ())));
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static(TEXT_PLAIN));
    headers.insert(CONTENT_DISPOSITION, disposition);
    headers.insert(X_CONTENT_TYPE_OPTIONS, HeaderValue::from_static(NOSNIFF));

    Ok(response)
}
