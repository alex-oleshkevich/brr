use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use brr_core::{Error, web::FetchResult};

use crate::ops::invalid;

#[cfg(test)]
mod tests;

const CACHE_MAX_ENTRIES: usize = 32;
const CACHE_MAX_BYTES: usize = 32 * 1024 * 1024;
const CURSOR_FIELD: &str = "cursor";
const CURSOR_EXPIRED: &str = "this page of the result expired; call web_fetch again";
const CURSOR_SEPARATOR: char = ':';

// Results longer than one page, kept for their cursors; entries never change once stored.
#[derive(Default)]
pub struct Cache {
    entries: Mutex<VecDeque<Entry>>,
}

struct Entry {
    id: String,
    at: Instant,
    bytes: usize,
    result: Arc<FetchResult>,
}

impl Cache {
    // The first page of `result`; the whole result is kept only when there is a next page.
    pub fn first_page(
        &self,
        result: FetchResult,
        page_bytes: usize,
        ttl: Duration,
        now: Instant,
    ) -> FetchResult {
        let end = page_end(&result.text, 0, page_bytes);
        if end == result.text.len() {
            return result;
        }

        let id = format!("{:032x}", rand::random::<u128>());
        let mut first = slice(&result, 0, end, Some(cursor(&id, end)));
        first.attempts = result.attempts.clone();
        first.instance_id = result.instance_id;
        first.tab_id = result.tab_id;

        let bytes = result.text.len()
            + result.url.len()
            + result.title.len()
            + serde_json::to_string(&result.attempts).map_or(0, |json| json.len());
        let mut entries = self.lock();
        drop_expired(&mut entries, ttl, now);
        entries.push_back(Entry {
            id,
            at: now,
            bytes,
            result: Arc::new(result),
        });
        let mut total: usize = entries.iter().map(|entry| entry.bytes).sum();
        while entries.len() > CACHE_MAX_ENTRIES || total > CACHE_MAX_BYTES {
            let Some(oldest) = entries.pop_front() else {
                break;
            };
            total -= oldest.bytes;
        }

        first
    }

    pub fn page(
        &self,
        cursor_text: &str,
        page_bytes: usize,
        ttl: Duration,
        now: Instant,
    ) -> Result<FetchResult, Error> {
        let expired = || invalid(CURSOR_FIELD, CURSOR_EXPIRED);
        let (id, offset) = cursor_text
            .rsplit_once(CURSOR_SEPARATOR)
            .ok_or_else(expired)?;
        let start: usize = offset.parse().map_err(|_| expired())?;

        let result = {
            let mut entries = self.lock();
            drop_expired(&mut entries, ttl, now);
            entries
                .iter()
                .find(|entry| entry.id == id)
                .map(|entry| Arc::clone(&entry.result))
                .ok_or_else(expired)?
        };
        if start >= result.text.len() || !result.text.is_char_boundary(start) {
            return Err(expired());
        }

        let end = page_end(&result.text, start, page_bytes);
        let next = (end < result.text.len()).then(|| cursor(id, end));

        Ok(slice(&result, start, end, next))
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Entry>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn drop_expired(entries: &mut VecDeque<Entry>, ttl: Duration, now: Instant) {
    entries.retain(|entry| now.saturating_duration_since(entry.at) <= ttl);
}

fn cursor(id: &str, offset: usize) -> String {
    format!("{id}{CURSOR_SEPARATOR}{offset}")
}

// A page ends after the last newline that fits; a line longer than a page is cut on a char boundary.
fn page_end(text: &str, start: usize, limit: usize) -> usize {
    if text.len() - start <= limit {
        return text.len();
    }

    let cut = text.floor_char_boundary(start + limit);
    match text[start..cut].rfind('\n') {
        Some(at) => start + at + 1,
        None => cut,
    }
}

// A later page: no attempts and no kept Tab, those belong to the call that fetched.
fn slice(
    result: &FetchResult,
    start: usize,
    end: usize,
    next_cursor: Option<String>,
) -> FetchResult {
    FetchResult {
        url: result.url.clone(),
        final_url: result.final_url.clone(),
        status: result.status,
        title: result.title.clone(),
        content_type: result.content_type,
        engine: result.engine,
        build_id: result.build_id,
        build_version: result.build_version.clone(),
        proxy: result.proxy.clone(),
        captcha: result.captcha.clone(),
        attempts: Vec::new(),
        text: result.text[start..end].to_owned(),
        total_bytes: result.total_bytes,
        text_truncated: result.text_truncated,
        next_cursor,
        instance_id: None,
        tab_id: None,
    }
}
