# Deployment

## Runtime boundary

The docs MCP is a separately deployed HTTP service. Cloudflare Pages serves the static Astro/Starlight site; it does not execute the Rust development binary.

```text
docs.fideslayer.com/
└── Cloudflare Pages → Astro/Starlight static output

docs.fideslayer.com/mcp
└── native Cloudflare Worker → stateless MCP SDK Streamable HTTP

docs.fideslayer.com/health
└── native Cloudflare Worker → health response
```

The native Worker in `wrangler.jsonc` attaches only the `/mcp*` and `/health` routes to `docs.fideslayer.com`. Cloudflare Pages continues to serve the documentation routes and generated artifacts.

The Worker uses the MCP SDK Web Standard Streamable HTTP transport in stateless mode. Every JSON-RPC request creates a request-scoped MCP server and transport; the Worker does not issue, require, or persist `Mcp-Session-Id` values. No Docker image, Container runtime, Container Registry, or Durable Object is involved.

## Public contract

```text
GET  https://docs.fideslayer.com/health
POST https://docs.fideslayer.com/mcp
GET  https://docs.fideslayer.com/docs-index.json
```

The ingress must preserve MCP `POST` and `GET` behavior, `Accept` and `Content-Type` headers, status codes, and streaming responses. It must not buffer, rewrite, or cache MCP traffic.

The Worker reads `DOCS_INDEX_URL` (defaulting to `https://docs.fideslayer.com/docs-index.json`) and caches a validated index through the Cloudflare Cache API. Documentation changes therefore do not require a Worker redeploy after the published index refreshes.

## Analytics

The Worker has a `MCP_ANALYTICS` Analytics Engine binding backed by the `docs_mcp_analytics` dataset. Analytics writes are scheduled with `waitUntil` and do not delay MCP responses.

Recorded event families are:

- `http:health`, `http:mcp`, and `http:other`
- `tool:search_docs`, `tool:fetch_doc`, and `tool:list_sections`
- `docs_index` cache hits, refreshes, stale-cache fallbacks, and errors

Each data point records an event/status index, request or tool duration, and a numeric result value such as result count or HTTP status. Raw queries, document contents, session IDs, and user identifiers are not recorded.

Use the Cloudflare Workers Analytics/Analytics Engine dashboard or SQL API to query usage, latency, errors, tool adoption, and docs-index cache behavior.

## Production status

The Worker is deployed and the public endpoints have been verified independently:

- `/health` returns HTTP `200` with the `fideslayer-docs-mcp` service identity.
- MCP `initialize` returns HTTP `200` without an `Mcp-Session-Id` response header.
- `tools/list` succeeds as an independent request without an MCP session header.
- `search_docs` and `fetch_doc` succeed against the published documentation index.

Use a normal HTTP client user agent for smoke tests. The docs zone may reject automated default signatures at the WAF layer with Cloudflare Error 1010 before the request reaches the Worker.

## Release procedure

1. Merge the docs-website change that generates and publishes `docs-index.json`.
2. Verify the artifact is available at `https://docs.fideslayer.com/docs-index.json`.
3. Merge this repository's `main` branch; GitHub Actions typechecks the Worker and runs `wrangler deploy`.
4. Verify `GET https://docs.fideslayer.com/health`.
5. Send MCP `initialize`, `notifications/initialized`, and `tools/list` requests to `https://docs.fideslayer.com/mcp`.
6. Call `search_docs` and `fetch_doc`, and verify returned URLs point to `docs.fideslayer.com`.
7. Confirm no `Mcp-Session-Id` is issued or required for follow-up requests.

The GitHub Actions deploy requires a Cloudflare API token with account-level `Workers Scripts: Edit` permission. Store it only as the repository secret `CLOUDFLARE_API_TOKEN`; do not put token values in this document or in repository files. The current production deployment was verified through the authenticated local Wrangler session while the CI token is being updated.

Do not treat a healthy static website as proof that `/mcp` is deployed. Verify the static artifact and each dynamic endpoint independently.
