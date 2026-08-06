use std::{env, net::SocketAddr, time::Duration};

use thiserror::Error;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub docs_index_url: String,
    pub refresh_interval: Duration,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("invalid {0}: {1}")]
    Invalid(&'static str, String),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let bind = env::var("DOCS_MCP_BIND")
            .unwrap_or_else(|_| "127.0.0.1:8090".into())
            .parse::<SocketAddr>()
            .map_err(|error| ConfigError::Invalid("DOCS_MCP_BIND", error.to_string()))?;
        let docs_index_url = env::var("DOCS_INDEX_URL")
            .unwrap_or_else(|_| "https://docs.fideslayer.com/docs-index.json".into());
        if !docs_index_url.starts_with("https://") {
            return Err(ConfigError::Invalid(
                "DOCS_INDEX_URL",
                "must use https".into(),
            ));
        }
        let refresh_seconds = env::var("DOCS_REFRESH_SECONDS")
            .unwrap_or_else(|_| "300".into())
            .parse::<u64>()
            .map_err(|error| ConfigError::Invalid("DOCS_REFRESH_SECONDS", error.to_string()))?;
        if refresh_seconds == 0 {
            return Err(ConfigError::Invalid(
                "DOCS_REFRESH_SECONDS",
                "must be greater than zero".into(),
            ));
        }
        Ok(Self {
            bind,
            docs_index_url,
            refresh_interval: Duration::from_secs(refresh_seconds),
        })
    }
}
