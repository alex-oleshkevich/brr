use std::sync::Arc;

use crate::{app::App, internal};

use super::chain::Miss;

const PDF_MAGIC: &[u8] = b"%PDF-";
const PDF_UNREADABLE: &str = "pdf_unreadable";

pub fn is_pdf(bytes: &[u8]) -> bool {
    bytes.starts_with(PDF_MAGIC)
}

// The permit moves into the blocking task: a caller that gives up does not free the worker
// before the extraction it started has ended.
pub async fn extract(app: &Arc<App>, bytes: Vec<u8>) -> Result<String, Miss> {
    let permit = Arc::clone(&app.web.pdf)
        .acquire_owned()
        .await
        .map_err(internal)?;

    let extracted = tokio::task::spawn_blocking(move || {
        let _permit = permit;

        pdf_extract::extract_text_from_mem(&bytes)
    })
    .await;

    match extracted {
        Ok(Ok(text)) => Ok(text),
        Ok(Err(error)) => Err(Miss::failed(PDF_UNREADABLE, &error.to_string())),
        Err(error) => Err(Miss::failed(PDF_UNREADABLE, &error.to_string())),
    }
}
