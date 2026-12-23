use std::{sync::Arc, time::Duration};

use axum::{Json, Router, middleware, routing::get};
use serde_json::json;
use tokio::net::TcpListener;
use tracing::info;

mod http_trace;
mod telemetry;

use fideslayer_docs_mcp::{config::Config, server::DocsMcp, state::AppState};
use rmcp::transport::streamable_http_server::{
    StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
};
use telemetry::init as init_telemetry;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let _telemetry = init_telemetry("fideslayer-docs-mcp")?;
    let config = Config::from_env()?;
    let bind = config.bind;
    let allowed_origins = config.allowed_origins.clone();
    let client = reqwest::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()?;
    let state = Arc::new(AppState::new(config, client));
    let mcp_state = state.clone();
    let mcp_service = StreamableHttpService::new(
        move || Ok(DocsMcp::new(mcp_state.clone())),
        NeverSessionManager::default().into(),
        StreamableHttpServerConfig::default()
            .with_allowed_origins(allowed_origins)
            .with_legacy_session_mode(false)
            .with_stateless_protocol_metadata_required(true),
    );
    let app = Router::new()
        .route("/health", get(health))
        .nest_service("/mcp", mcp_service)
        .layer(middleware::from_fn(http_trace::record_mcp_tool_name))
        .layer(http_trace::layer());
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
