use std::{env, net::SocketAddr, time::Duration};

use reqwest::Url;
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
        let allow_http_index = env::var("DOCS_MCP_ALLOW_HTTP_INDEX").as_deref() == Ok("true");
        let docs_index_url = docs_index_url(
            env::var("DOCS_INDEX_URL")
                .unwrap_or_else(|_| "https://docs.fideslayer.com/docs-index.json".into()),
            allow_http_index,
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

fn docs_index_url(value: String, allow_http: bool) -> Result<String, ConfigError> {
    let url = Url::parse(&value)
        .map_err(|error| ConfigError::Invalid("DOCS_INDEX_URL", error.to_string()))?;
    let scheme_allowed = url.scheme() == "https" || (allow_http && url.scheme() == "http");
    if !scheme_allowed {
        return Err(ConfigError::Invalid(
            "DOCS_INDEX_URL",
            "must use https, or http when DOCS_MCP_ALLOW_HTTP_INDEX=true".into(),
        ));
    }
    if url.fragment().is_some() {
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
    // `Url::parse` is WHATWG-lenient (`https:host`, stripped tabs, empty user
    // info `https://@host`); keep the strict rejections of the old parser.
    let Some((_, rest)) = value.split_once("://") else {
        return Err(ConfigError::Invalid(
            variable,
            "must include a scheme and an authority".into(),
        ));
    };
    if value.chars().any(|c| c.is_ascii_control() || c == ' ') {
        return Err(ConfigError::Invalid(
            variable,
            "must not include whitespace or control characters".into(),
        ));
    }
    if rest
        .split(['/', '?', '#'])
        .next()
        .is_some_and(|authority| authority.contains('@'))
    {
        return Err(ConfigError::Invalid(
            variable,
            "must not include user info".into(),
        ));
    }
    let url =
        Url::parse(value).map_err(|error| ConfigError::Invalid(variable, error.to_string()))?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err(ConfigError::Invalid(
            variable,
            "must not include user info".into(),
        ));
    }
    if !allow_path && (url.path() != "/" || url.query().is_some()) {
        return Err(ConfigError::Invalid(
            variable,
            "entries must be origins without a path or query".into(),
        ));
    }
    // RFC 6454 serialization: lowercases the scheme and host, converts IDN
    // hosts to punycode, and drops the scheme's default port, so entries
    // match the Origin header browsers send.
    let origin = url.origin();
    if !origin.is_tuple() {
        return Err(ConfigError::Invalid(
            variable,
            "must be an http or https origin with a host".into(),
        ));
    }
    Ok(origin.ascii_serialization())
}

#[cfg(test)]
mod index_url_tests;
#[cfg(test)]
mod tests;
