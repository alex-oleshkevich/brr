use std::{sync::Arc, time::Duration};

use brr_core::{
    Error,
    web::{BlockReason, MAX_SEARCH_LIMIT, SearchEngine, SearchHit, SearchParams, SearchResult},
};
use brr_engine::page::Page;
use futures::future::join_all;
use reqwest::{header::LOCATION, redirect::Policy};

use super::{
    chain::{self, Miss, Read, Reader, Request},
    serp,
};
use crate::{
    app::{App, CallClient},
    internal,
    ops::invalid,
};

#[cfg(test)]
mod tests;

const QUERY_FIELD: &str = "query";
const QUERY_HELP: &str = "give the words to search for";
const LIMIT_FIELD: &str = "limit";
const LIMIT_HELP: &str = "must be within 1..=30";
const REGION_FIELD: &str = "region";
const REGION_HELP: &str = "use a lowercase ISO 3166 alpha-2 country code such as \"de\"";
const REGION_LEN: usize = 2;
const GOTO_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_URL_BYTES: usize = 4096;
const WEB_SCHEMES: [&str; 2] = ["https://", "http://"];

pub async fn search(
    app: &Arc<App>,
    client: &CallClient,
    params: SearchParams,
) -> Result<SearchResult, Error> {
    if params.query.trim().is_empty() {
        return Err(invalid(QUERY_FIELD, QUERY_HELP));
    }
    let defaults = app.settings().search.clone();
    let engine = params.engine.unwrap_or(defaults.engine);
    let limit = params.limit.unwrap_or(defaults.limit);
    if !(1..=MAX_SEARCH_LIMIT).contains(&limit) {
        return Err(invalid(LIMIT_FIELD, LIMIT_HELP));
    }
    if let Some(region) = &params.region
        && (region.len() != REGION_LEN || !region.bytes().all(|byte| byte.is_ascii_lowercase()))
    {
        return Err(invalid(REGION_FIELD, REGION_HELP));
    }

    let url = serp::url(
        engine,
        &params.query,
        params.recency,
        params.region.as_deref(),
        params.locale.as_deref(),
        limit,
    );
    let won = chain::run(
        app,
        client,
        Request {
            url,
            engines: params.engines,
            proxy: params.proxy,
            locale: params.locale,
            timeout: params.timeout,
            keep: false,
            reader: Reader::Serp { engine, limit },
        },
    )
    .await?;
    let Read::Hits(mut results) = won.landed.read else {
        return Err(internal("a search read no results list"));
    };
    resolve_gotos(&app.web.goto, &mut results).await;

    Ok(SearchResult {
        query: params.query,
        engine,
        browser: won.build.source,
        proxy: won.proxy,
        attempts: won.attempts,
        results,
    })
}

// A page with neither results nor the engine's "no results" marker is not a results page.
pub async fn hits(page: &Page, engine: SearchEngine, limit: u32) -> Result<Vec<SearchHit>, Miss> {
    let extracted = page
        .evaluate_utility(&serp::extract_script(engine, limit))
        .await?;
    let (hits, no_results) = serp::parse_extracted(extracted)?;
    if hits.is_empty() && !no_results {
        return Err(Miss::Blocked(BlockReason::NoResultsMarkup));
    }

    Ok(hits)
}

pub(super) fn goto_client() -> Result<reqwest::Client, Error> {
    reqwest::Client::builder()
        .redirect(Policy::none())
        .timeout(GOTO_TIMEOUT)
        .build()
        .map_err(internal)
}

// Google hides the target behind /goto?; it is the Location of that link's redirect.
async fn resolve_gotos(http: &reqwest::Client, hits: &mut [SearchHit]) {
    let resolved = join_all(
        hits.iter()
            .filter(|hit| hit.url.starts_with(serp::GOOGLE_GOTO))
            .map(|hit| resolve(http, &hit.url)),
    )
    .await;

    let gotos = hits
        .iter_mut()
        .filter(|hit| hit.url.starts_with(serp::GOOGLE_GOTO));
    for (hit, target) in gotos.zip(resolved) {
        if let Some(target) = target {
            hit.url = target;
        }
    }
}

async fn resolve(http: &reqwest::Client, url: &str) -> Option<String> {
    let response = http.get(url).send().await.ok()?;
    if !response.status().is_redirection() {
        return None;
    }
    let target = response.headers().get(LOCATION)?.to_str().ok()?;

    (target.len() <= MAX_URL_BYTES && WEB_SCHEMES.iter().any(|scheme| target.starts_with(scheme)))
        .then(|| target.to_owned())
}
