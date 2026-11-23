use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use brr_core::{
    Error,
    web::{
        DEFAULT_FETCH_CONCURRENCY, FetchManyItem, FetchManyParams, FetchManyResult, FetchParams,
        FetchResult, MAX_FETCH_CONCURRENCY, MAX_FETCH_MANY,
    },
};
use futures::{StreamExt, stream};

use super::chain::{self, Read, Reader, Request};
use crate::{
    app::{App, CallClient},
    internal,
    ops::invalid,
};

const BYTES_PER_KB: usize = 1024;
const URL_FIELD: &str = "url";
const URL_SCHEMES: [&str; 3] = ["http", "https", "data"];
const URL_HELP: &str = "must start with http:, https: or data:";
const KEEP_FIELD: &str = "keep";
const KEEP_WITH_CURSOR: &str = "a cursor reads a stored result; leave keep out";
const URLS_FIELD: &str = "urls";
const URLS_HELP: &str = "give 1 to 10 URLs";
const CONCURRENCY_FIELD: &str = "concurrency";
const CONCURRENCY_HELP: &str = "must be within 1..=4";

pub async fn fetch(
    app: &Arc<App>,
    client: &CallClient,
    params: FetchParams,
) -> Result<FetchResult, Error> {
    let settings = app.settings();
    let page_bytes = kb(settings.fetch.page_kb);
    let max_text = kb(settings.fetch.max_text_kb);
    let ttl = Duration::from_secs(settings.fetch.cache_ttl_s);
    let keep = params.keep.unwrap_or(false);

    if let Some(cursor) = &params.cursor {
        if keep {
            return Err(invalid(KEEP_FIELD, KEEP_WITH_CURSOR));
        }

        return app.web.cache.page(cursor, page_bytes, ttl, Instant::now());
    }

    let allowed = params.url.split_once(':').is_some_and(|(scheme, _)| {
        URL_SCHEMES
            .iter()
            .any(|known| scheme.eq_ignore_ascii_case(known))
    });
    if !allowed {
        return Err(invalid(URL_FIELD, URL_HELP));
    }

    let won = chain::run(
        app,
        client,
        Request {
            url: params.url.clone(),
            engines: params.engines,
            proxy: params.proxy,
            locale: params.locale,
            timeout: params.timeout,
            keep,
            reader: Reader::Page(params.mode.unwrap_or_default()),
        },
    )
    .await?;
    let landed = won.landed;
    let Read::Text {
        mut text,
        content_type,
    } = landed.read
    else {
        return Err(internal("a fetch read no text"));
    };

    let text_truncated = text.len() > max_text;
    if text_truncated {
        text.truncate(text.floor_char_boundary(max_text));
    }
    let result = FetchResult {
        url: params.url,
        final_url: landed.final_url,
        status: landed.status,
        title: landed.title,
        content_type,
        engine: won.build.source,
        build_id: won.build.id,
        build_version: won.build.version,
        proxy: won.proxy,
        captcha: landed.captcha,
        attempts: won.attempts,
        total_bytes: u32::try_from(text.len()).unwrap_or(u32::MAX),
        text,
        text_truncated,
        next_cursor: None,
        instance_id: won.kept.then_some(landed.instance_id),
        tab_id: won.kept.then_some(landed.tab_id),
    };

    Ok(app
        .web
        .cache
        .first_page(result, page_bytes, ttl, Instant::now()))
}

// Each URL runs its own chain; a failure is that URL's item, never the whole call's.
pub async fn fetch_many(
    app: &Arc<App>,
    client: &CallClient,
    params: FetchManyParams,
) -> Result<FetchManyResult, Error> {
    if params.urls.is_empty() || params.urls.len() > MAX_FETCH_MANY {
        return Err(invalid(URLS_FIELD, URLS_HELP));
    }
    let concurrency = params.concurrency.unwrap_or(DEFAULT_FETCH_CONCURRENCY);
    if !(1..=MAX_FETCH_CONCURRENCY).contains(&concurrency) {
        return Err(invalid(CONCURRENCY_FIELD, CONCURRENCY_HELP));
    }

    let fetches = params.urls.clone().into_iter().map(|url| {
        let one = FetchParams {
            url: url.clone(),
            mode: params.mode,
            engines: params.engines.clone(),
            proxy: params.proxy.clone(),
            locale: params.locale.clone(),
            timeout: params.timeout,
            cursor: None,
            keep: None,
        };

        async move {
            match fetch(app, client, one).await {
                Ok(result) => FetchManyItem::Ok {
                    result: Box::new(result),
                },
                Err(error) => FetchManyItem::Error {
                    url,
                    code: error.code().to_owned(),
                    message: error.to_string(),
                },
            }
        }
    });
    let results: Vec<FetchManyItem> = stream::iter(fetches)
        .buffered(usize::from(concurrency))
        .collect()
        .await;

    Ok(FetchManyResult { results })
}

fn kb(value: u32) -> usize {
    usize::try_from(value)
        .unwrap_or(usize::MAX)
        .saturating_mul(BYTES_PER_KB)
}
