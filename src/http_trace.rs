//! HTTP request tracing with route, method, response status and MCP tool name on the span.

use std::time::Duration;

use axum::{
    extract::MatchedPath,
    http::{HeaderMap, Request, Response},
};
use tower_http::{
    classify::{ServerErrorsAsFailures, SharedClassifier},
    trace::{
        DefaultOnBodyChunk, DefaultOnEos, DefaultOnFailure, DefaultOnRequest, DefaultOnResponse,
        MakeSpan, OnResponse, TraceLayer,
    },
};
use tracing::{Span, field::Empty};

use fideslayer_docs_mcp::server::DocsMcp;

/// Route label of the nested MCP service and every path below it.
const MCP_ROUTE: &str = "/mcp";

/// Builds the request span: method, route and MCP tool name come from the
/// request head, the response status is recorded later. The body is never read.
#[derive(Clone, Copy, Debug, Default)]
pub struct MakeRequestSpan;

impl<B> MakeSpan<B> for MakeRequestSpan {
    fn make_span(&mut self, request: &Request<B>) -> Span {
        let route = route_label(request);
        let span = tracing::info_span!(
            "http.request",
            http.method = %request.method(),
            http.route = route,
            http.response.status_code = Empty,
            mcp.tool.name = Empty,
        );
        if route == MCP_ROUTE
            && let Some(name) = called_tool_name(request.headers())
        {
            span.record("mcp.tool.name", name);
        }
        span
    }
}

/// A fixed label for the nested MCP service, the matched route otherwise.
///
/// axum sets no `MatchedPath` for `/mcp/<anything>`, although the MCP service
/// answers it. Other unmatched paths get a fixed label instead of the raw path
/// to keep attribute cardinality bounded.
fn route_label<B>(request: &Request<B>) -> &str {
    let below_mcp = request.uri().path().strip_prefix(MCP_ROUTE);
    if below_mcp.is_some_and(|rest| rest.is_empty() || rest.starts_with('/')) {
        return MCP_ROUTE;
    }
    request
        .extensions()
        .get::<MatchedPath>()
        .map_or("unmatched", MatchedPath::as_str)
}

/// Records the response status on the request span, then keeps the default log line.
#[derive(Clone, Copy, Debug, Default)]
pub struct RecordStatus;

impl<B> OnResponse<B> for RecordStatus {
    fn on_response(self, response: &Response<B>, latency: Duration, span: &Span) {
        span.record("http.response.status_code", response.status().as_u16());
        DefaultOnResponse::default().on_response(response, latency, span);
    }
}

/// Layer type returned by [`layer`].
pub type HttpTraceLayer = TraceLayer<
    SharedClassifier<ServerErrorsAsFailures>,
    MakeRequestSpan,
    DefaultOnRequest,
    RecordStatus,
    DefaultOnBodyChunk,
    DefaultOnEos,
    DefaultOnFailure,
>;

/// The tracing layer applied to the whole HTTP application.
pub fn layer() -> HttpTraceLayer {
    TraceLayer::new_for_http()
        .make_span_with(MakeRequestSpan)
        .on_response(RecordStatus)
}

/// The tool name of a `tools/call` request, or `"unknown"` for any other name
/// so attacker-chosen names do not reach the trace backend.
///
/// Read from the `Mcp-Method` and `Mcp-Name` headers, which the MCP service
/// requires and rejects when they disagree with the body.
fn called_tool_name(headers: &HeaderMap) -> Option<&str> {
    if headers.get("mcp-method")? != "tools/call" {
        return None;
    }
    let name = headers.get("mcp-name")?.to_str().ok()?;
    Some(if DocsMcp::tool_router().has_route(name) {
        name
    } else {
        "unknown"
    })
}

#[cfg(test)]
#[path = "http_trace_tests.rs"]
mod tests;
