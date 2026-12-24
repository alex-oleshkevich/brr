use std::sync::Arc;

use brr_core::Error;
use tokio::sync::Semaphore;

mod cache;
mod chain;
mod fetch;
mod pdf;
mod search;
pub mod serp;
mod sites;

pub use fetch::{fetch, fetch_many};
pub use search::search;

// At most one PDF is parsed at a time, even after a caller that timed out left its extraction running.
const PDF_WORKERS: usize = 1;

pub struct Web {
    cache: cache::Cache,
    sites: sites::Sites,
    pdf: Arc<Semaphore>,
    // Reads a redirect's Location instead of following it.
    goto: reqwest::Client,
}

impl Web {
    pub fn new() -> Result<Web, Error> {
        Ok(Web {
            cache: cache::Cache::default(),
            sites: sites::Sites::default(),
            pdf: Arc::new(Semaphore::new(PDF_WORKERS)),
            goto: search::goto_client()?,
        })
    }
}
