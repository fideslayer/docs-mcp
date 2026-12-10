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
            bind_address(env::var("DOCS_MCP_BIND").unwrap_or_else(|_| "127.0.0.1:8090".into()))?;
        let docs_index_url = docs_index_url(
            env::var("DOCS_INDEX_URL")
                .unwrap_or_else(|_| "https://docs.fideslayer.com/docs-index.json".into()),
        )?;
        let configured_origins = env::var("DOCS_MCP_ALLOWED_ORIGINS").ok();
        let allowed_origins = allowed_origins(&docs_index_url, configured_origins.as_deref())?;
        let refresh_interval =
            refresh_interval(env::var("DOCS_REFRESH_SECONDS").unwrap_or_else(|_| "300".into()))?;
        Ok(Self {
            bind,
            docs_index_url,
            allowed_origins,
            refresh_interval,
        })
    }
}

fn bind_address(value: String) -> Result<SocketAddr, ConfigError> {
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

fn refresh_interval(value: String) -> Result<Duration, ConfigError> {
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
    let url = Url::parse(&value)
        .map_err(|error| ConfigError::Invalid("DOCS_INDEX_URL", error.to_string()))?;
    if url.scheme() != "https" {
        return Err(ConfigError::Invalid(
            "DOCS_INDEX_URL",
            "must use https".into(),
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
mod tests {
    use super::{
        ConfigError, MAX_REFRESH_SECONDS, allowed_origins, bind_address, docs_index_url, origin,
        refresh_interval,
    };

    #[test]
    fn preserves_valid_docs_mcp_bind_addresses() {
        for value in ["127.0.0.1:8090", "[::1]:8091", "0.0.0.0:65535", "[::]:1"] {
            let bind = bind_address(value.to_owned()).expect("valid bind address");
            assert_eq!(bind.to_string(), value);
        }
    }

    #[test]
    fn rejects_invalid_docs_mcp_bind_addresses() {
        assert!(matches!(
            bind_address("not-an-address".to_owned()),
            Err(ConfigError::Invalid("DOCS_MCP_BIND", _))
        ));
    }

    #[test]
    fn rejects_a_zero_docs_mcp_bind_port() {
        assert!(matches!(
            bind_address("127.0.0.1:0".to_owned()),
            Err(ConfigError::Invalid("DOCS_MCP_BIND", _))
        ));
    }

    #[test]
    fn rejects_a_zero_docs_refresh_interval() {
        assert!(matches!(
            refresh_interval("0".to_owned()),
            Err(ConfigError::Invalid("DOCS_REFRESH_SECONDS", _))
        ));
    }

    #[test]
    fn accepts_the_largest_safe_docs_refresh_interval() {
        assert!(refresh_interval(MAX_REFRESH_SECONDS.to_string()).is_ok());
    }

    #[test]
    fn rejects_a_docs_refresh_interval_above_the_safe_maximum() {
        assert!(matches!(
            refresh_interval((MAX_REFRESH_SECONDS + 1).to_string()),
            Err(ConfigError::Invalid("DOCS_REFRESH_SECONDS", _))
        ));
    }

    #[test]
    fn rejects_non_canonical_docs_refresh_intervals() {
        for value in [
            "",
            "not-a-number",
            "-1",
            "+1",
            " 1 ",
            "18446744073709551615",
        ] {
            assert!(matches!(
                refresh_interval(value.to_owned()),
                Err(ConfigError::Invalid("DOCS_REFRESH_SECONDS", _))
            ));
        }
    }

    #[test]
    fn rejects_insecure_or_malformed_docs_index_urls() {
        for value in [
            "http://docs.fideslayer.com/docs-index.json",
            "https://",
            "https://:443/docs-index.json",
        ] {
            assert!(matches!(
                docs_index_url(value.to_owned()),
                Err(ConfigError::Invalid("DOCS_INDEX_URL", _))
            ));
        }
    }

    #[test]
    fn accepts_case_insensitive_https_docs_index_urls() {
        assert!(docs_index_url("HTTPS://docs.fideslayer.com/docs-index.json".to_owned()).is_ok());
    }

    #[test]
    fn rejects_docs_index_urls_with_user_info() {
        assert!(matches!(
            docs_index_url("https://reader:secret@docs.fideslayer.com/docs-index.json".to_owned()),
            Err(ConfigError::Invalid("DOCS_INDEX_URL", _))
        ));
    }

    #[test]
    fn rejects_configured_origins_with_user_info() {
        assert!(matches!(
            allowed_origins(
                "https://docs.fideslayer.com/docs-index.json",
                Some("https://reader:secret@app.fideslayer.com"),
            ),
            Err(ConfigError::Invalid("DOCS_MCP_ALLOWED_ORIGINS", _))
        ));
    }

    #[test]
    fn rejects_docs_index_urls_with_fragments() {
        assert!(matches!(
            docs_index_url("https://docs.fideslayer.com/docs-index.json#preview".to_owned()),
            Err(ConfigError::Invalid("DOCS_INDEX_URL", _))
        ));
    }

    #[test]
    fn accepts_docs_index_urls_with_non_default_https_ports() {
        assert_eq!(
            docs_index_url("https://docs.fideslayer.com:8443/docs-index.json".to_owned()).unwrap(),
            "https://docs.fideslayer.com:8443/docs-index.json"
        );
    }

    #[test]
    fn defaults_allowed_origins_to_the_docs_site_origin() {
        assert_eq!(
            allowed_origins("https://docs.fideslayer.com/docs-index.json", None,).unwrap(),
            vec!["https://docs.fideslayer.com".to_owned()]
        );
    }

    #[test]
    fn deduplicates_configured_origins_after_trimming_and_normalizing_root_paths() {
        assert_eq!(
            allowed_origins(
                "https://docs.fideslayer.com/docs-index.json",
                Some(" https://app.fideslayer.com/, https://docs.fideslayer.com, https://app.fideslayer.com "),
            )
            .unwrap(),
            vec![
                "https://docs.fideslayer.com".to_owned(),
                "https://app.fideslayer.com".to_owned(),
            ]
        );
    }

    #[test]
    fn deduplicates_configured_origins_that_differ_only_by_host_casing() {
        assert_eq!(
            allowed_origins(
                "https://docs.fideslayer.com/docs-index.json",
                Some("https://APP.fideslayer.com, https://app.fideslayer.com"),
            )
            .unwrap(),
            vec![
                "https://docs.fideslayer.com".to_owned(),
                "https://app.fideslayer.com".to_owned(),
            ]
        );
    }

    #[test]
    fn preserves_a_configured_origin_non_default_port() {
        assert_eq!(
            allowed_origins(
                "https://docs.fideslayer.com/docs-index.json",
                Some("https://app.fideslayer.com:8443"),
            )
            .unwrap(),
            vec![
                "https://docs.fideslayer.com".to_owned(),
                "https://app.fideslayer.com:8443".to_owned(),
            ]
        );
    }

    #[test]
    fn preserves_a_configured_ipv6_origin() {
        assert_eq!(
            allowed_origins(
                "https://docs.fideslayer.com/docs-index.json",
                Some("http://[::1]:3000"),
            )
            .unwrap(),
            vec![
                "https://docs.fideslayer.com".to_owned(),
                "http://[::1]:3000".to_owned(),
            ]
        );
    }

    #[test]
    fn ignores_blank_configured_origin_entries() {
        assert_eq!(
            allowed_origins(
                "https://docs.fideslayer.com/docs-index.json",
                Some(" , \t,\n "),
            )
            .unwrap(),
            vec!["https://docs.fideslayer.com".to_owned()]
        );
    }

    #[test]
    fn derives_the_docs_site_origin_from_the_index_url() {
        assert_eq!(
            origin(
                "DOCS_INDEX_URL",
                "https://docs.fideslayer.com/docs-index.json",
                true
            )
            .unwrap(),
            "https://docs.fideslayer.com"
        );
    }

    #[test]
    fn canonicalizes_docs_index_host_casing_in_the_derived_origin() {
        assert_eq!(
            origin(
                "DOCS_INDEX_URL",
                "https://DOCS.FIDESLAYER.COM/docs-index.json",
                true
            )
            .unwrap(),
            "https://docs.fideslayer.com"
        );
    }

    #[test]
    fn rejects_configured_origins_with_paths() {
        assert!(
            origin(
                "DOCS_MCP_ALLOWED_ORIGINS",
                "https://app.fideslayer.com/mcp",
                false
            )
            .is_err()
        );
    }

    #[test]
    fn rejects_configured_origins_with_queries() {
        assert!(
            origin(
                "DOCS_MCP_ALLOWED_ORIGINS",
                "https://app.fideslayer.com?preview=true",
                false
            )
            .is_err()
        );
    }

    #[test]
    fn canonicalizes_configured_origins_with_fragments() {
        assert_eq!(
            origin(
                "DOCS_MCP_ALLOWED_ORIGINS",
                "https://app.fideslayer.com#preview",
                false
            )
            .unwrap(),
            "https://app.fideslayer.com"
        );
    }

    #[test]
    fn deduplicates_configured_origins_that_differ_only_by_scheme_casing() {
        assert_eq!(
            allowed_origins(
                "https://docs.fideslayer.com/docs-index.json",
                Some("HTTPS://app.fideslayer.com, https://app.fideslayer.com"),
            )
            .unwrap(),
            vec![
                "https://docs.fideslayer.com".to_owned(),
                "https://app.fideslayer.com".to_owned(),
            ]
        );
    }

    #[test]
    fn rejects_invalid_configured_origins_at_the_config_boundary() {
        assert!(matches!(
            allowed_origins(
                "https://docs.fideslayer.com/docs-index.json",
                Some("https://app.fideslayer.com/mcp"),
            ),
            Err(ConfigError::Invalid("DOCS_MCP_ALLOWED_ORIGINS", _))
        ));
    }

    #[test]
    fn rejects_origins_without_a_scheme_or_authority() {
        for value in ["//app.fideslayer.com", "https:/"] {
            assert!(
                origin("DOCS_MCP_ALLOWED_ORIGINS", value, false).is_err(),
                "expected malformed origin {value} to be rejected"
            );
        }
    }

    #[test]
    fn drops_the_default_port_from_configured_origins() {
        assert_eq!(
            allowed_origins(
                "https://docs.fideslayer.com:443/docs-index.json",
                Some("https://app.fideslayer.com:443, http://localhost:80"),
            )
            .unwrap(),
            vec![
                "https://docs.fideslayer.com".to_owned(),
                "https://app.fideslayer.com".to_owned(),
                "http://localhost".to_owned(),
            ]
        );
    }

    #[test]
    fn serializes_internationalized_hosts_as_punycode() {
        assert_eq!(
            origin("DOCS_MCP_ALLOWED_ORIGINS", "https://bücher.example", false).unwrap(),
            "https://xn--bcher-kva.example"
        );
    }

    #[test]
    fn rejects_origins_without_a_tuple_origin() {
        for value in ["mailto:docs@fideslayer.com", "file:///etc/passwd"] {
            assert!(
                origin("DOCS_MCP_ALLOWED_ORIGINS", value, false).is_err(),
                "expected {value} to be rejected"
            );
        }
    }
}
