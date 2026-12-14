use std::{
    io::SeekFrom,
    ops::RangeInclusive,
    path::{Path, PathBuf},
    str::Chars,
};

use brr_core::{Error, InstanceId, TextOut};
use brr_store::instance;
use schemars::JsonSchema;
use serde::Serialize;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt},
};

use crate::{app::App, internal};

#[cfg(test)]
mod tests;

const DEFAULT_TAIL_KB: u32 = 64;
const TAIL_KB: RangeInclusive<u32> = 1..=1024;
const MAX_KB_FIELD: &str = "max_kb";
const BYTES_PER_KB: u64 = 1024;
const MAX_LINE_CHARS: usize = 2000;
const ESC: char = '\u{1b}';
const BEL: char = '\u{7}';
const ELLIPSIS: char = '…';
const NO_LOG: &str = "log file";
const NO_LIVE_LOG: &str = "log of an attached browser";

#[derive(Serialize, JsonSchema)]
pub struct Tail {
    pub text: TextOut,
    // The whole file, which is more than `text` when it was cut.
    pub size_bytes: u64,
    pub truncated: bool,
}

pub fn tail_kb(max_kb: Option<u32>) -> Result<u32, Error> {
    let max_kb = max_kb.unwrap_or(DEFAULT_TAIL_KB);
    if !TAIL_KB.contains(&max_kb) {
        return Err(Error::InvalidArgument {
            field: MAX_KB_FIELD.to_owned(),
            message: format!("must be {} to {}", TAIL_KB.start(), TAIL_KB.end()),
        });
    }

    Ok(max_kb)
}

// A Live browser's output is not brr's to keep: it has no log.
pub async fn of_instance(app: &App, instance_id: InstanceId) -> Result<PathBuf, Error> {
    app.store
        .run(move |c| instance::get(c, &instance_id))
        .await?
        .log_path
        .ok_or_else(|| Error::NotFound {
            what: NO_LIVE_LOG.to_owned(),
        })
}

pub async fn open(path: &Path) -> Result<File, Error> {
    File::open(path).await.map_err(|_| Error::NotFound {
        what: NO_LOG.to_owned(),
    })
}

pub async fn tail(path: &Path, max_kb: u32) -> Result<Tail, Error> {
    let mut file = open(path).await?;
    let size_bytes = file.metadata().await.map_err(internal)?.len();
    let cap = u64::from(max_kb) * BYTES_PER_KB;
    let start = size_bytes.saturating_sub(cap);
    file.seek(SeekFrom::Start(start)).await.map_err(internal)?;
    let mut bytes = Vec::new();
    file.take(cap)
        .read_to_end(&mut bytes)
        .await
        .map_err(internal)?;

    let text = String::from_utf8_lossy(&bytes);
    let truncated = start > 0;
    // A cut file starts inside a line.
    let whole = match text.split_once('\n') {
        Some((_, rest)) if truncated => rest,
        _ => &text,
    };

    Ok(Tail {
        text: TextOut(clean(whole)),
        size_bytes,
        truncated,
    })
}

// Browser output is hostile text: escape sequences go whole, every other control character but a
// tab goes, and each line is capped.
pub fn clean(text: &str) -> String {
    text.lines().map(clean_line).collect::<Vec<_>>().join("\n")
}

fn clean_line(line: &str) -> String {
    let mut cleaned = String::new();
    let mut chars = line.chars();
    let mut kept = 0;

    while let Some(c) = chars.next() {
        if c == ESC {
            skip_escape(&mut chars);
            continue;
        }
        if c.is_control() && c != '\t' {
            continue;
        }
        if kept == MAX_LINE_CHARS {
            cleaned.push(ELLIPSIS);
            break;
        }
        cleaned.push(c);
        kept += 1;
    }

    cleaned
}

// CSI runs to its final byte, OSC to BEL or ESC \; any other escape is two characters.
fn skip_escape(chars: &mut Chars<'_>) {
    match chars.next() {
        Some('[') => {
            let _ = chars.find(|c| ('@'..='~').contains(c));
        }
        Some(']') if chars.find(|c| *c == BEL || *c == ESC) == Some(ESC) => {
            chars.next();
        }
        _ => {}
    }
}
