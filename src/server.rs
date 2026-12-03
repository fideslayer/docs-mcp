use std::{borrow::Cow, sync::Arc};

use rmcp::{
    ErrorData as McpError, RoleServer,
    handler::server::wrapper::Parameters,
    model::{CallToolResult, ContentBlock, ProtocolVersion},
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

    #[tool(
        description = "Search FidesLayer documentation by terms.",
        annotations(read_only_hint = true)
    )]
    async fn search_docs(
        &self,
        Parameters(input): Parameters<SearchInput>,
        _: RequestContext<RoleServer>,
    ) -> Result<CallToolResult, McpError> {
        let index = match self.state.ensure_fresh().await {
            Ok(index) => index,
            Err(error) => return Ok(failure(error)),
        };
        let limit = search_limit(input.limit);
        let locale = input.locale.as_deref().unwrap_or("en");
        let documents = index
            .search(&input.query, limit, Some(locale))
            .into_iter()
            .map(|document| {
                json!({
                    "slug": document.slug,
                    "locale": document.locale,
                    "canonicalSlug": document.canonical_slug.as_deref().unwrap_or_default(),
                    "title": document.title,
                    "description": document.description,
                    "url": document.url,
                })
            })
            .collect::<Vec<_>>();
        Ok(success(
            &json!({ "query": input.query, "documents": documents }),
        ))
    }

    #[tool(
        description = "Fetch one FidesLayer documentation page by exact slug.",
        annotations(read_only_hint = true)
    )]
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
            Some(document) => Ok(success(&json!(document))),
            None => Ok(failure(format!(
                "documentation slug not found: {}",
                input.slug
            ))),
        }
    }

    #[tool(
        description = "List the available FidesLayer documentation pages.",
        annotations(read_only_hint = true)
    )]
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
                    "canonicalSlug": document.canonical_slug.as_deref().unwrap_or_default(),
                    "title": document.title,
                    "url": document.url,
                })
            })
            .collect::<Vec<_>>();
        Ok(success(&json!({ "documents": documents })))
    }
}

#[tool_handler(router = Self::tool_router())]
impl rmcp::ServerHandler for DocsMcp {
    fn supported_protocol_versions(&self) -> Cow<'static, [ProtocolVersion]> {
        Cow::Borrowed(&[ProtocolVersion::V_2026_07_28])
    }
}

fn search_limit(limit: Option<u8>) -> usize {
    limit.unwrap_or(10).clamp(1, 20) as usize
}

fn success(value: &serde_json::Value) -> CallToolResult {
    CallToolResult::success(vec![ContentBlock::text(value.to_string())])
}

fn failure(message: impl Into<String>) -> CallToolResult {
    CallToolResult::error(vec![ContentBlock::text(message.into())])
}

#[cfg(test)]
mod tests {
    use std::{sync::Arc, time::Duration};

    use rmcp::ServerHandler;

    use super::{DocsMcp, failure, search_limit, success};
    use crate::{config::Config, state::AppState};

    #[test]
    fn tool_router_exposes_docs_tools() {
        let mut names = DocsMcp::tool_router()
            .list_all()
            .into_iter()
            .map(|tool| tool.name.to_string())
            .collect::<Vec<_>>();
        names.sort();

        assert_eq!(names, ["fetch_doc", "list_sections", "search_docs"]);
    }

    #[test]
    fn every_docs_tool_is_annotated_read_only() {
        for tool in DocsMcp::tool_router().list_all() {
            let read_only = tool.annotations.as_ref().and_then(|a| a.read_only_hint);
            assert_eq!(
                read_only,
                Some(true),
                "{} must be annotated read-only",
                tool.name
            );
        }
    }

    #[test]
    fn search_limit_defaults_and_stays_within_the_documented_bounds() {
        assert_eq!(search_limit(None), 10);
        assert_eq!(search_limit(Some(0)), 1);
        assert_eq!(search_limit(Some(1)), 1);
        assert_eq!(search_limit(Some(20)), 20);
        assert_eq!(search_limit(Some(21)), 20);
        assert_eq!(search_limit(Some(u8::MAX)), 20);
    }

    #[test]
    fn tool_successes_preserve_the_json_text_payload() {
        let payload = serde_json::json!({
            "documents": [{ "title": "שלום café", "markdown": "First line\n\"quoted\"" }],
            "next": null,
        });
        let result =
            serde_json::to_value(success(payload.clone())).expect("tool result should serialize");

        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["isError"], false);
        assert_eq!(result["content"].as_array().unwrap().len(), 1);
        assert_eq!(result["content"][0]["type"], "text");
        let text = result["content"][0]["text"].as_str().unwrap();
        assert_eq!(
            serde_json::from_str::<serde_json::Value>(text).unwrap(),
            payload
        );
    }

    #[test]
    fn tool_failures_preserve_the_caller_visible_mcp_error_contract() {
        let result = serde_json::to_value(failure("documentation slug not found: missing"))
            .expect("tool result should serialize");

        assert_eq!(result["resultType"], "complete");
        assert_eq!(result["isError"], true);
        assert_eq!(result["content"][0]["type"], "text");
        assert_eq!(
            result["content"][0]["text"],
            "documentation slug not found: missing"
        );
    }

    #[test]
    fn advertises_only_the_modern_protocol_version() {
        let state = Arc::new(AppState::new(
            Config {
                bind: "127.0.0.1:8090".parse().unwrap(),
                docs_index_url: "https://docs.fideslayer.com/docs-index.json".into(),
                allowed_origins: vec!["https://docs.fideslayer.com".into()],
                refresh_interval: Duration::from_secs(300),
            },
            reqwest::Client::new(),
        ));
        let versions = DocsMcp::new(state).supported_protocol_versions();

        assert_eq!(
            versions.as_ref(),
            [rmcp::model::ProtocolVersion::V_2026_07_28]
        );
    }
}
