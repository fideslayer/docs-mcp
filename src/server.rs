use std::sync::Arc;

use rmcp::{
    ErrorData as McpError, RoleServer,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock},
    service::RequestContext,
    tool, tool_handler, tool_router,
};
use schemars::JsonSchema;
use serde::Deserialize;
use serde_json::json;

use crate::state::AppState;

#[derive(Clone)]
pub struct DocsMcp {
    state: Arc<AppState>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct SearchInput {
    /// Terms to search for in titles, descriptions, and Markdown content.
    pub query: String,
    /// Optional locale filter. Defaults to English.
    pub locale: Option<String>,
    /// Maximum number of matching documents to return.
    pub limit: Option<u8>,
}

#[derive(Debug, Deserialize, JsonSchema)]
pub struct FetchInput {
    /// Exact document slug, for example `quickstart` or `mcp`.
    pub slug: String,
}

#[tool_router]
impl DocsMcp {
    pub fn new(state: Arc<AppState>) -> Self {
        Self { state }
    }

    #[tool(description = "Search FidesLayer documentation by terms.")]
    async fn search_docs(
        &self,
        Parameters(input): Parameters<SearchInput>,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let index = match self.state.ensure_fresh().await {
            Ok(index) => index,
            Err(error) => return Ok(failure(error)),
        };
        let limit = input.limit.unwrap_or(10).clamp(1, 20) as usize;
        let locale = input.locale.as_deref().unwrap_or("en");
        let documents = index
            .search(&input.query, limit, Some(locale))
            .into_iter()
            .map(|document| {
                json!({
                    "slug": document.slug,
                    "locale": document.locale,
                    "canonicalSlug": document.canonical_slug,
                    "title": document.title,
                    "description": document.description,
                    "url": document.url,
                })
            })
            .collect::<Vec<_>>();
        Ok(success(
            json!({ "query": input.query, "documents": documents }),
        ))
    }

    #[tool(description = "Fetch one FidesLayer documentation page by exact slug.")]
    async fn fetch_doc(
        &self,
        Parameters(input): Parameters<FetchInput>,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let index = match self.state.ensure_fresh().await {
            Ok(index) => index,
            Err(error) => return Ok(failure(error)),
        };
        match index.get(&input.slug) {
            Some(document) => Ok(success(json!(document))),
            None => Ok(failure(format!(
                "documentation slug not found: {}",
                input.slug
            ))),
        }
    }

    #[tool(description = "List the available FidesLayer documentation pages.")]
    async fn list_sections(
        &self,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let index = match self.state.ensure_fresh().await {
            Ok(index) => index,
            Err(error) => return Ok(failure(error)),
        };
        let documents = index
            .documents
            .iter()
            .map(|document| {
                json!({
                    "slug": document.slug,
                    "locale": document.locale,
                    "canonicalSlug": document.canonical_slug,
                    "title": document.title,
                    "url": document.url,
                })
            })
            .collect::<Vec<_>>();
        Ok(success(json!({ "documents": documents })))
    }
}

#[tool_handler(router = Self::tool_router())]
impl rmcp::ServerHandler for DocsMcp {}

fn success(value: serde_json::Value) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(value.to_string())])
}

fn failure(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.into())])
}

#[cfg(test)]
mod tests {
    use super::DocsMcp;

    #[test]
    fn tool_router_exposes_docs_tools() {
        let names = DocsMcp::tool_router()
            .list_all()
            .into_iter()
            .map(|tool| tool.name.to_string())
            .collect::<Vec<_>>();
        assert!(names.iter().any(|name| name == "search_docs"));
        assert!(names.iter().any(|name| name == "fetch_doc"));
        assert!(names.iter().any(|name| name == "list_sections"));
    }
}
