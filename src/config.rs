use std::{env, net::SocketAddr, time::Duration};

use thiserror::Error;

const MAX_REFRESH_SECONDS: u64 = 9_007_199_254_740;

#[derive(Clone, Debug)]
pub struct Config {
    pub bind: SocketAddr,
    pub docs_index_url: String,
    pub allowed_origins: Vec<String>,
    pub refresh_interval: Duration,
}

#[derive(Debug, Error)]
pub enum ConfigError {
    #[error("invalid {0}: {1}")]
    Invalid(&'static str, String),
}

impl Config {
    pub fn from_env() -> Result<Self, ConfigError> {
        let bind =
            bind_address(&env::var("DOCS_MCP_BIND").unwrap_or_else(|_| "127.0.0.1:8090".into()))?;
        let docs_index_url = docs_index_url(
            env::var("DOCS_INDEX_URL")
                .unwrap_or_else(|_| "https://docs.fideslayer.com/docs-index.json".into()),
        )?;
        let configured_origins = env::var("DOCS_MCP_ALLOWED_ORIGINS").ok();
        let allowed_origins = allowed_origins(&docs_index_url, configured_origins.as_deref())?;
        let refresh_interval =
            refresh_interval(&env::var("DOCS_REFRESH_SECONDS").unwrap_or_else(|_| "300".into()))?;
        Ok(Self {
            bind,
            docs_index_url,
            allowed_origins,
            refresh_interval,
        })
    }
}

fn bind_address(value: &str) -> Result<SocketAddr, ConfigError> {
    let bind = value
        .parse::<SocketAddr>()
        .map_err(|error| ConfigError::Invalid("DOCS_MCP_BIND", error.to_string()))?;
    if bind.port() == 0 {
        return Err(ConfigError::Invalid(
            "DOCS_MCP_BIND",
            "port must be greater than zero".into(),
        ));
    }
    Ok(bind)
}

fn refresh_interval(value: &str) -> Result<Duration, ConfigError> {
    if value.is_empty() || !value.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(ConfigError::Invalid(
            "DOCS_REFRESH_SECONDS",
            "must be a positive whole number".into(),
        ));
    }
    let refresh_seconds = value
        .parse::<u64>()
        .map_err(|error| ConfigError::Invalid("DOCS_REFRESH_SECONDS", error.to_string()))?;
    if refresh_seconds == 0 || refresh_seconds > MAX_REFRESH_SECONDS {
        return Err(ConfigError::Invalid(
            "DOCS_REFRESH_SECONDS",
            "must be a positive whole number within the supported range".into(),
        ));
    }
    Ok(Duration::from_secs(refresh_seconds))
}

fn docs_index_url(value: String) -> Result<String, ConfigError> {
    if !value
        .get(.."https://".len())
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("https://"))
    {
        return Err(ConfigError::Invalid(
            "DOCS_INDEX_URL",
            "must use https".into(),
        ));
    }
    if value.contains('#') {
        return Err(ConfigError::Invalid(
            "DOCS_INDEX_URL",
            "must not include a fragment".into(),
        ));
    }
    origin("DOCS_INDEX_URL", &value, true)?;
    Ok(value)
}

fn allowed_origins(
    docs_index_url: &str,
    configured_origins: Option<&str>,
) -> Result<Vec<String>, ConfigError> {
    let mut origins = vec![origin("DOCS_INDEX_URL", docs_index_url, true)?];
    if let Some(configured) = configured_origins {
        for value in configured
            .split(',')
            .map(str::trim)
            .filter(|value| !value.is_empty())
        {
            let origin = origin("DOCS_MCP_ALLOWED_ORIGINS", value, false)?;
            if !origins.contains(&origin) {
                origins.push(origin);
            }
        }
    }
    Ok(origins)
}

fn origin(variable: &'static str, value: &str, allow_path: bool) -> Result<String, ConfigError> {
    let uri = value
        .parse::<http::Uri>()
        .map_err(|error| ConfigError::Invalid(variable, error.to_string()))?;
    let scheme = uri
        .scheme_str()
        .ok_or_else(|| ConfigError::Invalid(variable, "must include a scheme".into()))?;
    let authority = uri
        .authority()
        .ok_or_else(|| ConfigError::Invalid(variable, "must include an authority".into()))?;
    if authority.host().is_empty() {
        return Err(ConfigError::Invalid(
            variable,
            "must include a non-empty host".into(),
        ));
    }
    if authority.as_str().contains('@') {
        return Err(ConfigError::Invalid(
            variable,
            "must not include user info".into(),
        ));
    }
    if !allow_path && (uri.path() != "/" || uri.query().is_some()) {
        return Err(ConfigError::Invalid(
            variable,
            "entries must be origins without a path or query".into(),
        ));
    }
    let host = authority.host().to_ascii_lowercase();
    match authority.port() {
        Some(port) => Ok(format!("{scheme}://{host}:{port}")),
        None => Ok(format!("{scheme}://{host}")),
    }
}

#[cfg(test)]
mod tests;
