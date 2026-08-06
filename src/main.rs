use std::sync::Arc;

use axum::{Json, Router, routing::get};
use serde_json::json;
use tokio::net::TcpListener;
use tracing::info;

use fideslayer_docs_mcp::{config::Config, server::DocsMcp, state::AppState};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::local::LocalSessionManager,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    tracing_subscriber::fmt::init();
    let config = Config::from_env()?;
    let bind = config.bind;
    let state = Arc::new(AppState::new(config, reqwest::Client::new()));
    let mcp_state = state.clone();
    let mcp_service = StreamableHttpService::new(
        move || Ok(DocsMcp::new(mcp_state.clone())),
        LocalSessionManager::default().into(),
        StreamableHttpServerConfig::default(),
    );
    let app = Router::new()
        .route("/health", get(health))
        .nest_service("/mcp", mcp_service);
    let listener = TcpListener::bind(bind).await?;
    info!(%bind, "FidesLayer docs MCP listening");
    axum::serve(listener, app).await?;
    Ok(())
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({
        "status": "ok",
        "service": "fideslayer-docs-mcp",
        "endpoint": "/mcp"
    }))
}
