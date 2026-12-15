use super::{allowed_origins, docs_index_url};

#[test]
fn accepts_http_docs_index_urls_for_in_network_sources() {
    let accepted = docs_index_url("http://docs/docs-index.json".to_owned())
        .expect("in-network http index accepted");
    assert_eq!(accepted, "http://docs/docs-index.json");

    let origins = allowed_origins(&accepted, None).expect("origins resolved");
    assert_eq!(origins, vec!["http://docs".to_owned()]);
}
