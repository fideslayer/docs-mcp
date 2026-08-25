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

It caches the bundle in memory, refreshes it after `DOCS_REFRESH_SECONDS`, and serves the last known good cache if a later refresh fails.

## Tools

- `search_docs` — searches title, description, and Markdown content. All query terms must match. It defaults to English and accepts an optional `locale` filter.
- `fetch_doc` — returns one complete document by exact slug.
- `list_sections` — lists all available documents and canonical URLs.

## Local development

```sh
cargo nextest run --locked
npm ci
npm run typecheck
cargo run
```

The default local endpoints are:

```text
GET  http://127.0.0.1:8090/health
POST http://127.0.0.1:8090/mcp
```

`/mcp` implements the MCP 2026-07-28 Streamable HTTP transport. It is stateless: every request carries its own protocol metadata and the service neither creates nor accepts `Mcp-Session-Id` values. Modern HTTP clients must send the matching `MCP-Protocol-Version` and `Mcp-Method` headers (plus `Mcp-Name` for `tools/call`).

Use a local or test HTTPS URL for the production-style source. The service accepts the source URL through `DOCS_INDEX_URL`; the configuration rejects non-HTTPS values when loaded from the environment.

## Configuration

| Variable | Default | Description |
|---|---|---|
| `DOCS_MCP_BIND` | `127.0.0.1:8090` | Listener address |
| `DOCS_INDEX_URL` | `https://docs.fideslayer.com/docs-index.json` | Published docs bundle |
| `DOCS_MCP_ALLOWED_ORIGINS` | docs-site origin | Comma-separated browser origins permitted to call `/mcp` |
| `DOCS_REFRESH_SECONDS` | `300` | Cache refresh interval |

## Deployment

The production service is a native Cloudflare Worker; it does not use a Docker image or container runtime. See `DEPLOYMENT.md` for the hostname and routing contract.
