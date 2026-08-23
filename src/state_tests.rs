use std::time::Duration;

use crate::{config::Config, index::DocsIndex, state::AppState};
use reqwest::Client;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

#[tokio::test]
async fn serves_stale_cache_when_refresh_fails() {
    let server = MockServer::start().await;
    let payload = serde_json::json!({
        "schemaVersion": 1,
        "generatedAt": "now",
        "source": "test",
        "documents": [{
            "slug": "quickstart",
            "locale": "en",
            "canonicalSlug": "quickstart",
            "title": "Quickstart",
            "description": "Start here",
            "audience": null,
            "url": "https://docs.fideslayer.com/quickstart/",
            "markdown": "Create a Flow."
        }]
    });
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;

    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            refresh_interval: Duration::ZERO,
        },
        Client::new(),
    );
    state.ensure_fresh().await.unwrap();

    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;

    let stale = state.ensure_fresh().await.unwrap();
    assert_eq!(stale.documents[0].slug, "quickstart");
}

#[tokio::test]
async fn fetches_and_validates_published_index() {
    let server = MockServer::start().await;
    let payload = serde_json::json!({
        "schemaVersion": 1,
        "generatedAt": "now",
        "source": "test",
        "documents": [{
            "slug": "quickstart",
            "locale": "en",
            "canonicalSlug": "quickstart",
            "title": "Quickstart",
            "description": "Start here",
            "audience": null,
            "url": "https://docs.fideslayer.com/quickstart/",
            "markdown": "Create a Flow."
        }]
    });
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    let index: DocsIndex = state.ensure_fresh().await.unwrap();
    assert_eq!(index.documents[0].slug, "quickstart");
    assert_eq!(index.documents[0].markdown, "Create a Flow.");
    assert_eq!(index.documents[0].locale, "en");
}
