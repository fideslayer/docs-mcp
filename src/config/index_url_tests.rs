use super::{ConfigError, allowed_origins, docs_index_url};

#[test]
fn rejects_http_docs_index_urls_by_default() {
    assert!(matches!(
        docs_index_url("http://docs/docs-index.json".to_owned(), false),
        Err(ConfigError::Invalid("DOCS_INDEX_URL", _))
    ));
}

#[test]
fn accepts_http_docs_index_urls_when_explicitly_allowed() {
    let accepted = docs_index_url("http://docs/docs-index.json".to_owned(), true)
        .expect("in-network http index accepted with the flag");
    assert_eq!(accepted, "http://docs/docs-index.json");

    let origins = allowed_origins(&accepted, None).expect("origins resolved");
    assert_eq!(origins, vec!["http://docs".to_owned()]);
}

#[test]
fn always_rejects_other_schemes_even_when_http_is_allowed() {
    for value in ["ftp://docs/docs-index.json", "file:///docs-index.json"] {
        assert!(matches!(
            docs_index_url(value.to_owned(), true),
            Err(ConfigError::Invalid("DOCS_INDEX_URL", _))
        ));
    }
}
