use std::{
    collections::VecDeque,
    sync::{Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use brr_core::BuildSource;
use tokio::time::Instant;

#[cfg(test)]
mod tests;

const MAX_SITES: usize = 1000;
// A block is often temporary, so the configured order gets another chance after this.
const REMEMBER_FOR: Duration = Duration::from_secs(24 * 60 * 60);

// The browser that got through on a host where another one failed, oldest first.
#[derive(Default)]
pub struct Sites {
    entries: Mutex<VecDeque<Site>>,
}

struct Site {
    host: String,
    engine: BuildSource,
    at: Instant,
}

impl Sites {
    // `engines` with the remembered one moved to the front.
    pub fn order(
        &self,
        host: &str,
        mut engines: Vec<BuildSource>,
        now: Instant,
    ) -> Vec<BuildSource> {
        let remembered = self
            .lock()
            .iter()
            .find(|site| site.host == host && now.saturating_duration_since(site.at) < REMEMBER_FOR)
            .map(|site| site.engine);

        if let Some(at) = engines
            .iter()
            .position(|engine| Some(*engine) == remembered)
        {
            engines[..=at].rotate_right(1);
        }

        engines
    }

    pub fn remember(&self, host: &str, engine: BuildSource, now: Instant) {
        let mut entries = self.lock();

        entries.retain(|site| site.host != host);
        entries.push_back(Site {
            host: host.to_owned(),
            engine,
            at: now,
        });
        if entries.len() > MAX_SITES {
            entries.pop_front();
        }
    }

    fn lock(&self) -> MutexGuard<'_, VecDeque<Site>> {
        self.entries.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
