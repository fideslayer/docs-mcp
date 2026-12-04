use std::sync::Arc;
use std::time::Instant;

use reqwest::Client;
use tokio::sync::{Mutex, RwLock};

use crate::{config::Config, index::DocsIndex};

#[derive(Clone)]
pub struct AppState {
    pub config: Config,
    pub client: Client,
    cache: Arc<RwLock<Option<Cache>>>,
    refresh: Arc<Mutex<()>>,
}

#[derive(Clone)]
struct Cache {
    index: DocsIndex,
    fetched_at: Instant,
}

impl AppState {
    pub fn new(config: Config, client: Client) -> Self {
        Self {
            config,
            client,
            cache: Arc::new(RwLock::new(None)),
            refresh: Arc::new(Mutex::new(())),
        }
    }

    pub async fn ensure_fresh(&self) -> Result<DocsIndex, String> {
        let cached = self.cache.read().await.clone();
        if let Some(cache) = cached.as_ref()
            && cache.fetched_at.elapsed() < self.config.refresh_interval
        {
            return Ok(cache.index.clone());
        }
        let _refresh = self.refresh.lock().await;
        let cached = self.cache.read().await.clone();
        if let Some(cache) = cached.as_ref()
            && cache.fetched_at.elapsed() < self.config.refresh_interval
        {
            return Ok(cache.index.clone());
        }
        match self.fetch().await {
            Ok(index) => Ok(index),
            Err(error) => match cached {
                Some(cache) => {
                    tracing::warn!(%error, "docs refresh failed; serving stale cache");
                    *self.cache.write().await = Some(Cache {
                        index: cache.index.clone(),
                        fetched_at: Instant::now(),
                    });
                    Ok(cache.index)
                }
                None => Err(error),
            },
        }
    }

    async fn fetch(&self) -> Result<DocsIndex, String> {
        let response = self
            .client
            .get(&self.config.docs_index_url)
            .send()
            .await
            .map_err(|error| format!("fetch docs index: {error}"))?
            .error_for_status()
            .map_err(|error| format!("docs index returned an error: {error}"))?;
        let index = response
            .json::<DocsIndex>()
            .await
            .map_err(|error| format!("decode docs index: {error}"))?
            .validate()?;
        *self.cache.write().await = Some(Cache {
            index: index.clone(),
            fetched_at: Instant::now(),
        });
        Ok(index)
    }
}

#[cfg(test)]
#[path = "state_tests.rs"]
mod tests;
