use std::{
    io::{Read, Write},
    net::{Shutdown, SocketAddr},
    sync::{Arc, Mutex},
};

use axum::{
    Router,
    routing::{get, post},
};
use tracing::subscriber::DefaultGuard;
use tracing_subscriber::fmt::MakeWriter;

use super::*;

#[derive(Clone, Default)]
struct Captured(Arc<Mutex<Vec<u8>>>);

impl Captured {
    /// Drains the log text written so far.
    fn take(&self) -> String {
        let bytes = std::mem::take(&mut *self.0.lock().expect("log buffer lock"));
        String::from_utf8(bytes).expect("utf-8 logs")
    }
}

impl Write for Captured {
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

/// Serves an app wired like `main`: the MCP service is nested under `/mcp`.
/// The stand-in service echoes the body it receives.
async fn serve() -> (SocketAddr, Captured, DefaultGuard) {
    let captured = Captured::default();
    let subscriber = tracing_subscriber::fmt()
        .with_writer(captured.clone())
        .with_max_level(tracing::Level::DEBUG)
        .with_ansi(false)
        .finish();
    let guard = tracing::subscriber::set_default(subscriber);
    let app = Router::new()
        .route("/health", get(|| async { "ok" }))
        .nest_service("/mcp", post(|body: String| async move { body }))
        .layer(layer());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind test listener");
    let address = listener.local_addr().expect("local address");
    tokio::spawn(async move { axum::serve(listener, app).await });
    (address, captured, guard)
}

/// Posts a body with `tools/call`-style headers and returns the echoed response.
async fn call(address: SocketAddr, path: &str, method: &str, name: &str) -> (u16, String) {
    let response = reqwest::Client::new()
        .post(format!("http://{address}{path}"))
        .header("Mcp-Method", method)
        .header("Mcp-Name", name)
        .body("payload")
        .send()
        .await
        .expect("request");
    let status = response.status().as_u16();
    (status, response.text().await.expect("response body"))
}

#[tokio::test]
async fn request_span_carries_method_route_and_status() {
    let (address, captured, _guard) = serve().await;

    let health = reqwest::get(format!("http://{address}/health"))
        .await
        .expect("health request");
    assert_eq!(health.status(), 200);

    let logs = captured.take();
    assert!(logs.contains("http.method=GET"), "logs: {logs}");
    assert!(logs.contains("http.route=\"/health\""), "logs: {logs}");
    assert!(
        logs.contains("http.response.status_code=200"),
        "logs: {logs}"
    );
}

#[tokio::test]
async fn every_path_of_the_mcp_service_has_the_same_route_and_tool_name() {
    let (address, captured, _guard) = serve().await;

    for path in ["/mcp", "/mcp/", "/mcp/foo", "/mcp/foo/bar"] {
        let response = call(address, path, "tools/call", "search_docs").await;
        assert_eq!(response, (200, "payload".to_owned()), "path: {path}");

        let logs = captured.take();
        assert!(logs.contains("http.route=\"/mcp\""), "{path}: {logs}");
        assert!(
            logs.contains("mcp.tool.name=\"search_docs\""),
            "{path}: {logs}"
        );
    }
}

#[tokio::test]
async fn paths_outside_the_mcp_service_carry_no_tool_name() {
    let (address, captured, _guard) = serve().await;

    for (path, route) in [("/mcpfoo", "unmatched"), ("/health", "/health")] {
        call(address, path, "tools/call", "search_docs").await;

        let logs = captured.take();
        let expected = format!("http.route=\"{route}\"");
        assert!(logs.contains(&expected), "{path}: {logs}");
        assert!(!logs.contains("mcp.tool.name"), "{path}: {logs}");
    }
}

#[tokio::test]
async fn only_tools_call_names_known_tools() {
    let (address, captured, _guard) = serve().await;

    call(address, "/mcp", "tools/call", "drop_everything").await;
    let logs = captured.take();
    assert!(logs.contains("mcp.tool.name=\"unknown\""), "logs: {logs}");
    assert!(!logs.contains("drop_everything"), "logs: {logs}");

    call(address, "/mcp", "prompts/get", "search_docs").await;
    let logs = captured.take();
    assert!(!logs.contains("mcp.tool.name"), "logs: {logs}");
}

#[tokio::test]
async fn an_unreadable_body_is_answered_by_the_service_not_the_trace_layer() {
    let (address, _captured, _guard) = serve().await;

    let response = tokio::task::spawn_blocking(move || {
        let mut stream = std::net::TcpStream::connect(address).expect("connect");
        stream
            .write_all(b"POST /mcp HTTP/1.1\r\nHost: localhost\r\nContent-Length: 100\r\n\r\nshort")
            .expect("send truncated request");
        stream.shutdown(Shutdown::Write).expect("half close");
        let mut response = String::new();
        stream.read_to_string(&mut response).expect("read response");
        response
    })
    .await
    .expect("client task");

    assert!(
        response.contains("Failed to buffer the request body"),
        "response: {response}"
    );
}
