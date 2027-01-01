# FidesLayer docs MCP

Documentation-only MCP service for FidesLayer.

## Responsibilities

This service exposes documentation tools only. It does not proxy the global/customer MCP and does not access the Product API.

```text
https://mcp.fideslayer.com/mcp  → global/customer MCP
https://docs.fideslayer.com/mcp → this docs-only MCP
```

The service downloads the generated documentation bundle from the public docs site:

```text
https://docs.fideslayer.com/docs-index.json
```

The Cloudflare Worker caches the bundle with the Cloudflare Cache API. The native Rust server keeps an in-memory cache. Both refresh after `DOCS_REFRESH_SECONDS` and serve the last known good cache if a later refresh fails.

## Tools

- `search_docs` — searches title, description, and Markdown content. All query terms must match. The native Rust server searches English documents by default and accepts an optional `locale` filter; the Cloudflare Worker searches its whole documentation index and does not expose a locale parameter. The optional `limit` defaults to 10. The Rust server clamps it to 1 through 20 documents, while the Worker accepts only whole-number limits in that range.
- `fetch_doc` — returns one complete document by exact slug.
- `list_sections` — lists all available documents and canonical URLs.

## Local development

```sh
npm ci
npm test
npm run lint # ratchet: fails on any new warning
npm run dev
```

ESLint's `eslint-config-agent` preset pulls in `eslint-config-developit` (GPL-3.0) as a dev-only dependency. License review: it is a development tool, is not distributed with the Worker, and has no effect on the deployed Worker. `npm run typecheck` runs TypeScript 6 through `tsc6` (the `typescript` alias pins `@typescript/typescript6`); the TypeScript 7 native compiler (`@typescript/native`) serves the ESLint tooling only.

## Native Rust development

To exercise the native Rust server independently, install `cargo-nextest` first if it is not already available. The native test command requires it:

```sh
cargo install cargo-nextest --locked
```

```sh
cargo fmt --all -- --check
cargo nextest run --locked
cargo clippy --locked --all-targets --all-features -- -D warnings
RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items
cargo run
```

The Rust server listens on `http://127.0.0.1:8090` by default; set `DOCS_MCP_BIND` to use a different local address.

Wrangler serves the Worker locally at `http://127.0.0.1:8787` by default. The available endpoints are:

```text
GET  http://127.0.0.1:8787/health
POST http://127.0.0.1:8787/mcp
```

`/mcp` implements the MCP 2025-11-25 Streamable HTTP transport. It is stateless: every request carries its own protocol metadata and the service neither creates, persists, nor emits `Mcp-Session-Id` values. Incoming `Mcp-Session-Id` headers are ignored. Clients must accept both `application/json` and `text/event-stream` responses, and send the matching `MCP-Protocol-Version` header.

The native Rust server supports only the MCP 2026-07-28 Streamable HTTP protocol version.

The native Rust server requires `DOCS_INDEX_URL` to use HTTPS. Set `DOCS_MCP_ALLOW_HTTP_INDEX=true` to also accept an `http` URL for an in-network source such as `http://docs/docs-index.json`; other schemes are always rejected. The Worker does not validate its optional `DOCS_INDEX_URL` binding, so configure that value as an HTTPS endpoint too. Rust tests that need a local mock source construct `Config` directly rather than setting this environment variable.

## Configuration

| Variable | Runtime | Default | Description |
|---|---|---|---|
| `DOCS_INDEX_URL` | Worker and Rust binary | `https://docs.fideslayer.com/docs-index.json` | Published docs bundle |
| `DOCS_REFRESH_SECONDS` | Worker and Rust binary | `300` | Cache refresh interval in whole seconds; accepts values from `1` through `9007199254740` |
| `MCP_ANALYTICS` | Worker | configured in `wrangler.jsonc` | Analytics Engine binding for operational telemetry |
| `DOCS_MCP_BIND` | Rust binary | `127.0.0.1:8090` | Local HTTP bind address; the Worker does not read this variable |
| `DOCS_MCP_ALLOWED_ORIGINS` | Rust binary | unset | Optional comma-separated extra browser origins allowed to call the native MCP endpoint. Each value must be an origin without a path or query; fragments are ignored during origin canonicalization and duplicates are ignored. |
| `DOCS_MCP_ALLOW_HTTP_INDEX` | Rust binary | unset | Set to `true` to accept an `http` scheme for `DOCS_INDEX_URL`, for private in-network sources. HTTPS remains the default. |

The Worker uses `MCP_ANALYTICS`, `DOCS_INDEX_URL`, and `DOCS_REFRESH_SECONDS`. The Rust binary derives the documentation site's browser origin automatically and accepts `DOCS_MCP_ALLOWED_ORIGINS` only when local development needs additional browsers to call its MCP endpoint; it does not change the docs index source.

## Observability

The native Rust server emits structured logs; set `RUST_LOG` to select its log
filter (the default is `info`). Optional vendor-neutral tracing is enabled only
when either standard OTLP endpoint variable is non-blank:

- `OTEL_EXPORTER_OTLP_ENDPOINT`
- `OTEL_EXPORTER_OTLP_TRACES_ENDPOINT`

When tracing is enabled, spans are exported over OTLP/HTTP with a five-second
exporter timeout. Leaving both variables unset or blank keeps trace export
disabled while structured logs remain available.

## Deployment

The production service is a TypeScript Cloudflare Worker; it does not use a Docker image or container runtime. See `DEPLOYMENT.md` for the hostname and routing contract.
