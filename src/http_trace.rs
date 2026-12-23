//! HTTP request tracing with route, method, response status and MCP tool name on the span.

use std::time::Duration;

use axum::{
    body::{Body, to_bytes},
    extract::MatchedPath,
    http::{Method, Request, Response, header::CONTENT_LENGTH},
    middleware::Next,
    response::IntoResponse,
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

/// Largest JSON-RPC body whose tool name is read. Bigger or unsized bodies pass through unread.
const MAX_TOOL_PEEK_BYTES: usize = 1024 * 1024;

/// Builds the request span: method and matched route are known up front,
/// the response status and MCP tool name are recorded later.
#[derive(Clone, Copy, Debug, Default)]
pub struct MakeRequestSpan;

impl<B> MakeSpan<B> for MakeRequestSpan {
    fn make_span(&mut self, request: &Request<B>) -> Span {
        // Unmatched paths have no MatchedPath extension; use a fixed label
        // instead of the raw path to keep attribute cardinality bounded.
        let route = request
            .extensions()
            .get::<MatchedPath>()
            .map_or("unmatched", MatchedPath::as_str);
        tracing::info_span!(
            "http.request",
            http.method = %request.method(),
            http.route = route,
            http.response.status_code = Empty,
            mcp.tool.name = Empty,
        )
    }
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
///
/// Apply it outside [`record_mcp_tool_name`] so the tool name reaches the request span.
pub fn layer() -> HttpTraceLayer {
    TraceLayer::new_for_http()
        .make_span_with(MakeRequestSpan)
        .on_response(RecordStatus)
}

/// Middleware that copies the called MCP tool name onto the current request span.
///
/// Reads a small JSON-RPC POST body and puts it back unchanged. Bodies without a
/// known length, or longer than the peek limit, are not read at all.
pub async fn record_mcp_tool_name(request: Request<Body>, next: Next) -> Response<Body> {
    if request.method() != Method::POST || !peekable(&request) {
        return next.run(request).await;
    }
    let (parts, body) = request.into_parts();
    let Ok(bytes) = to_bytes(body, MAX_TOOL_PEEK_BYTES).await else {
        return axum::http::StatusCode::BAD_REQUEST.into_response();
    };
    if let Some(name) = called_tool_name(&bytes) {
        Span::current().record("mcp.tool.name", name.as_str());
    }
    next.run(Request::from_parts(parts, Body::from(bytes)))
        .await
}

fn peekable(request: &Request<Body>) -> bool {
    request
        .headers()
        .get(CONTENT_LENGTH)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| value.parse::<usize>().ok())
        .is_some_and(|length| length <= MAX_TOOL_PEEK_BYTES)
}

/// The tool name for a `tools/call` request, or `"unknown"` for any other name
/// so attacker-chosen names do not reach the trace backend.
fn called_tool_name(body: &[u8]) -> Option<String> {
    let value: serde_json::Value = serde_json::from_slice(body).ok()?;
    if value.get("method")?.as_str()? != "tools/call" {
        return None;
    }
    let name = value.pointer("/params/name")?.as_str()?;
    Some(if DocsMcp::tool_router().has_route(name) {
        name.to_owned()
    } else {
        "unknown".to_owned()
    })
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use axum::{
        Router, middleware,
        routing::{get, post},
    };
    use tracing_subscriber::fmt::MakeWriter;

    use super::{called_tool_name, layer, record_mcp_tool_name};

    #[derive(Clone, Default)]
    struct Captured(Arc<Mutex<Vec<u8>>>);

    impl std::io::Write for Captured {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            self.0
                .lock()
                .expect("log buffer lock")
                .extend_from_slice(buf);
            Ok(buf.len())
        }

        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for Captured {
        type Writer = Captured;

        fn make_writer(&'a self) -> Self::Writer {
            self.clone()
        }
    }

    #[test]
    fn reads_only_tools_call_names() {
        let call =
            br#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"fetch_doc"}}"#;
        assert_eq!(called_tool_name(call).as_deref(), Some("fetch_doc"));
        let unknown = br#"{"method":"tools/call","params":{"name":"drop_everything"}}"#;
        assert_eq!(called_tool_name(unknown).as_deref(), Some("unknown"));
        let list = br#"{"method":"tools/list"}"#;
        assert_eq!(called_tool_name(list), None);
        assert_eq!(called_tool_name(b"not json"), None);
    }

    #[tokio::test]
    async fn request_span_carries_method_route_status_and_tool_name() {
        let captured = Captured::default();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(captured.clone())
            .with_max_level(tracing::Level::DEBUG)
            .with_ansi(false)
            .finish();
        let _guard = tracing::subscriber::set_default(subscriber);

        let app = Router::new()
            .route("/health", get(|| async { "ok" }))
            .route("/mcp", post(|| async { "ok" }))
            .layer(middleware::from_fn(record_mcp_tool_name))
            .layer(layer());
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind test listener");
        let address = listener.local_addr().expect("local address");
        let server = tokio::spawn(async move { axum::serve(listener, app).await });

        let client = reqwest::Client::new();
        let health = client
            .get(format!("http://{address}/health"))
            .send()
            .await
            .expect("health request");
        assert_eq!(health.status(), 200);
        let mcp = client
            .post(format!("http://{address}/mcp"))
            .body(
                r#"{"jsonrpc":"2.0","id":1,"method":"tools/call","params":{"name":"search_docs"}}"#,
            )
            .send()
            .await
            .expect("mcp request");
        assert_eq!(mcp.status(), 200);
        server.abort();

        let logs = String::from_utf8(captured.0.lock().expect("log buffer lock").clone())
            .expect("utf-8 logs");
        assert!(logs.contains("http.method=GET"), "logs: {logs}");
        assert!(logs.contains("http.route=\"/health\""), "logs: {logs}");
        assert!(
            logs.contains("http.response.status_code=200"),
            "logs: {logs}"
        );
        assert!(logs.contains("http.route=\"/mcp\""), "logs: {logs}");
        assert!(
            logs.contains("mcp.tool.name=\"search_docs\""),
            "logs: {logs}"
        );
    }
}
