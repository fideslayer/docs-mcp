use std::time::Duration;

use crate::{config::Config, index::DocsIndex, state::AppState};
use reqwest::Client;
use wiremock::{
    Mock, MockServer, ResponseTemplate,
    matchers::{method, path},
};

fn valid_index_payload() -> serde_json::Value {
    serde_json::json!({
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
    })
}

#[tokio::test]
async fn serves_stale_cache_when_refresh_fails() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(valid_index_payload()))
        .mount(&server)
        .await;

    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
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
async fn returns_fetch_error_when_initial_index_load_fails() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    let error = state.ensure_fresh().await.unwrap_err();
    assert!(error.starts_with("docs index returned an error:"));
}

#[tokio::test]
async fn recovers_when_the_initial_index_load_becomes_available() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(503))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    assert!(state.ensure_fresh().await.is_err());
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(valid_index_payload()))
        .mount(&server)
        .await;

    assert_eq!(
        state.ensure_fresh().await.unwrap().documents[0].slug,
        "quickstart"
    );
}

#[tokio::test]
async fn returns_decode_error_when_initial_index_load_is_malformed() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string("not valid JSON"))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    let error = state.ensure_fresh().await.unwrap_err();
    assert!(error.starts_with("decode docs index:"));
}

#[tokio::test]
async fn returns_fetch_error_when_initial_index_load_times_out() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_millis(100)))
        .mount(&server)
        .await;
    let client = Client::builder()
        .timeout(Duration::from_millis(50))
        .build()
        .unwrap();
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        client,
    );

    let error = state.ensure_fresh().await.unwrap_err();
    assert!(error.starts_with("fetch docs index:"));
}

#[tokio::test]
async fn serves_stale_cache_when_refresh_response_is_malformed() {
    let server = MockServer::start().await;
    let payload = valid_index_payload();
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::ZERO,
        },
        Client::new(),
    );

    state.ensure_fresh().await.unwrap();
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_string("not valid JSON"))
        .mount(&server)
        .await;

    let stale = state.ensure_fresh().await.unwrap();
    assert_eq!(stale.documents[0].slug, "quickstart");
}

#[tokio::test]
async fn serves_stale_cache_when_refresh_validation_fails() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "schemaVersion": 1,
            "generatedAt": "now",
            "source": "test",
            "documents": []
        })))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::ZERO,
        },
        Client::new(),
    );

    state.ensure_fresh().await.unwrap();
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "schemaVersion": 1,
            "generatedAt": "now",
            "source": "test",
            "documents": [{ "slug": "", "title": "Invalid", "description": "", "url": "", "markdown": "" }]
        })))
        .mount(&server)
        .await;

    assert!(state.ensure_fresh().await.unwrap().documents.is_empty());
}

#[tokio::test]
async fn serves_stale_cache_when_refresh_times_out() {
    let server = MockServer::start().await;
    let payload = valid_index_payload();
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;
    let client = Client::builder()
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::ZERO,
        },
        client,
    );

    state.ensure_fresh().await.unwrap();
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_delay(Duration::from_secs(3)))
        .mount(&server)
        .await;

    let stale = state.ensure_fresh().await.unwrap();
    assert_eq!(stale.documents[0].slug, "quickstart");
}

#[tokio::test]
async fn serves_stale_cache_when_refresh_returns_an_http_error() {
    let server = MockServer::start().await;
    let payload = valid_index_payload();
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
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
async fn serves_stale_cache_when_refresh_cannot_connect() {
    let server = MockServer::start().await;
    let payload = valid_index_payload();
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;
    let mut state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::ZERO,
        },
        Client::new(),
    );

    state.ensure_fresh().await.unwrap();
    let unavailable = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
    state.config.docs_index_url = format!(
        "http://{}/docs-index.json",
        unavailable.local_addr().unwrap()
    );
    drop(unavailable);

    let stale = state.ensure_fresh().await.unwrap();
    assert_eq!(stale.documents[0].slug, "quickstart");
}

#[tokio::test]
async fn reuses_a_reset_stale_cache_without_another_request_after_a_refresh_failure() {
    let server = MockServer::start().await;
    let payload = valid_index_payload();
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .expect(1)
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_millis(100),
        },
        Client::new(),
    );

    state.ensure_fresh().await.unwrap();
    tokio::time::sleep(Duration::from_millis(110)).await;
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(503))
        .expect(1)
        .mount(&server)
        .await;

    let stale = state.ensure_fresh().await.unwrap();
    assert_eq!(stale.documents[0].slug, "quickstart");

    let reused = state.ensure_fresh().await.unwrap();
    assert_eq!(reused.documents[0].slug, "quickstart");
    server.verify().await;
}

#[tokio::test]
async fn returns_an_independent_copy_of_a_reset_stale_cached_index() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(valid_index_payload()))
        .expect(1)
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_millis(100),
        },
        Client::new(),
    );

    state.ensure_fresh().await.unwrap();
    tokio::time::sleep(Duration::from_millis(110)).await;
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(503))
        .expect(1)
        .mount(&server)
        .await;

    let mut stale = state.ensure_fresh().await.unwrap();
    stale.documents[0].title = "Changed by a caller".into();

    assert_eq!(
        state.ensure_fresh().await.unwrap().documents[0].title,
        "Quickstart"
    );
    server.verify().await;
}

#[tokio::test]
async fn returns_validation_error_when_initial_index_has_an_empty_slug() {
    let server = MockServer::start().await;
    let payload = serde_json::json!({
        "schemaVersion": 1,
        "generatedAt": "now",
        "source": "test",
        "documents": [{
            "slug": "",
            "locale": "en",
            "canonicalSlug": "",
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
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    assert_eq!(
        state.ensure_fresh().await.unwrap_err(),
        "docs index contains an empty slug"
    );
}

#[tokio::test]
async fn returns_validation_error_when_initial_index_has_an_insecure_document_url() {
    let server = MockServer::start().await;
    let mut payload = valid_index_payload();
    payload["documents"][0]["url"] = serde_json::json!("http://docs.fideslayer.com/quickstart/");
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    assert_eq!(
        state.ensure_fresh().await.unwrap_err(),
        "docs index contains an invalid document URL"
    );
}

#[tokio::test]
async fn returns_validation_error_when_initial_index_has_an_unsupported_schema() {
    let server = MockServer::start().await;
    let payload = serde_json::json!({
        "schemaVersion": 2,
        "generatedAt": "now",
        "source": "test",
        "documents": []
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
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    assert_eq!(
        state.ensure_fresh().await.unwrap_err(),
        "unsupported docs index schema 2"
    );
}

#[tokio::test]
async fn returns_validation_error_when_initial_index_has_duplicate_slugs() {
    let server = MockServer::start().await;
    let payload = serde_json::json!({
        "schemaVersion": 1,
        "generatedAt": "now",
        "source": "test",
        "documents": [
            {
                "slug": "quickstart",
                "locale": "en",
                "canonicalSlug": "quickstart",
                "title": "Quickstart",
                "description": "Start here",
                "audience": null,
                "url": "https://docs.fideslayer.com/quickstart/",
                "markdown": "Create a Flow."
            },
            {
                "slug": "quickstart",
                "locale": "en",
                "canonicalSlug": "quickstart-copy",
                "title": "Duplicate quickstart",
                "description": "Duplicate entry",
                "audience": null,
                "url": "https://docs.fideslayer.com/quickstart-copy/",
                "markdown": "Duplicate content."
            }
        ]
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
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    assert_eq!(
        state.ensure_fresh().await.unwrap_err(),
        "docs index contains a duplicate slug: quickstart"
    );
}

#[tokio::test]
async fn fetches_and_validates_published_index() {
    let server = MockServer::start().await;
    let payload = valid_index_payload();
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    let index: DocsIndex = state.ensure_fresh().await.unwrap();
    assert_eq!(index.documents[0].slug, "quickstart");
    assert_eq!(index.documents[0].markdown, "Create a Flow.");
    assert_eq!(index.documents[0].locale, "en");
}

#[tokio::test]
async fn reuses_a_fresh_cached_index_without_another_request() {
    let server = MockServer::start().await;
    let payload = valid_index_payload();
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(payload))
        .expect(1)
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    let first = state.ensure_fresh().await.unwrap();
    let second = state.ensure_fresh().await.unwrap();

    assert_eq!(first.documents[0].slug, second.documents[0].slug);
    server.verify().await;
}

#[tokio::test]
async fn returns_an_independent_copy_of_the_fresh_cached_index() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(valid_index_payload()))
        .expect(1)
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    let mut first = state.ensure_fresh().await.unwrap();
    first.documents[0].title = "Changed by a caller".into();

    assert_eq!(
        state.ensure_fresh().await.unwrap().documents[0].title,
        "Quickstart"
    );
    server.verify().await;
}

#[tokio::test]
async fn replaces_an_expired_cached_index_and_reuses_the_refresh_result() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "schemaVersion": 1,
            "generatedAt": "before-refresh",
            "source": "test",
            "documents": []
        })))
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_millis(100),
        },
        Client::new(),
    );

    assert!(state.ensure_fresh().await.unwrap().documents.is_empty());
    tokio::time::sleep(Duration::from_millis(110)).await;
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "schemaVersion": 1,
            "generatedAt": "after-refresh",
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
        })))
        .expect(1)
        .mount(&server)
        .await;

    assert_eq!(
        state.ensure_fresh().await.unwrap().documents[0].slug,
        "quickstart"
    );
    assert_eq!(
        state.ensure_fresh().await.unwrap().documents[0].slug,
        "quickstart"
    );
    server.verify().await;
}

#[tokio::test]
async fn coalesces_concurrent_stale_refreshes() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(50))
                .set_body_json(serde_json::json!({
                    "schemaVersion": 1,
                    "generatedAt": "now",
                    "source": "test",
                    "documents": []
                })),
        )
        .expect(2)
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_millis(100),
        },
        Client::new(),
    );

    state.ensure_fresh().await.unwrap();
    tokio::time::sleep(Duration::from_millis(110)).await;
    let (first, second) = tokio::join!(state.ensure_fresh(), state.ensure_fresh());

    assert!(first.is_ok());
    assert!(second.is_ok());
    server.verify().await;
}

#[tokio::test]
async fn coalesces_concurrent_stale_refresh_failures() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "schemaVersion": 1,
            "generatedAt": "now",
            "source": "test",
            "documents": []
        })))
        .expect(1)
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_millis(100),
        },
        Client::new(),
    );

    state.ensure_fresh().await.unwrap();
    tokio::time::sleep(Duration::from_millis(110)).await;
    server.reset().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(503).set_delay(Duration::from_millis(50)))
        .expect(1)
        .mount(&server)
        .await;

    let (first, second) = tokio::join!(state.ensure_fresh(), state.ensure_fresh());

    assert!(first.unwrap().documents.is_empty());
    assert!(second.unwrap().documents.is_empty());
    server.verify().await;
}

#[tokio::test]
async fn coalesces_concurrent_initial_refreshes() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_delay(Duration::from_millis(50))
                .set_body_json(valid_index_payload()),
        )
        .expect(1)
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    let (first, second) = tokio::join!(state.ensure_fresh(), state.ensure_fresh());

    assert_eq!(first.unwrap().documents[0].slug, "quickstart");
    assert_eq!(second.unwrap().documents[0].slug, "quickstart");
    server.verify().await;
}

#[tokio::test]
async fn returns_fetch_errors_to_concurrent_initial_refreshes() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/docs-index.json"))
        .respond_with(ResponseTemplate::new(503).set_delay(Duration::from_millis(50)))
        .expect(2)
        .mount(&server)
        .await;
    let state = AppState::new(
        Config {
            bind: "127.0.0.1:8090".parse().unwrap(),
            docs_index_url: format!("{}/docs-index.json", server.uri()),
            allowed_origins: vec![server.uri()],
            refresh_interval: Duration::from_secs(300),
        },
        Client::new(),
    );

    let (first, second) = tokio::join!(state.ensure_fresh(), state.ensure_fresh());

    assert!(
        first
            .unwrap_err()
            .starts_with("docs index returned an error:")
    );
    assert!(
        second
            .unwrap_err()
            .starts_with("docs index returned an error:")
    );
    server.verify().await;
}
