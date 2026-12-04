# Deployment

## Runtime boundary

The docs MCP is a separately deployed HTTP service. Cloudflare Pages serves the static Astro/Starlight site; it does not execute the Rust development binary.

```text
docs.fideslayer.com/
└── Cloudflare Pages → Astro/Starlight static output

docs.fideslayer.com/mcp
└── TypeScript Cloudflare Worker → stateless MCP SDK Streamable HTTP

docs.fideslayer.com/health
└── TypeScript Cloudflare Worker → health response
```

The TypeScript Worker in `wrangler.jsonc` attaches only the `/mcp*` and `/health` routes to `docs.fideslayer.com`. Cloudflare Pages continues to serve the documentation routes and generated artifacts.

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
- `document:search_result` and `document:fetch_doc` for aggregate documentation-demand review
- `docs_index` cache hits, refreshes, stale-cache fallbacks, and errors

Each data point uses `index1` for the event family, `blob1` for the fixed service identity, `blob2` for the outcome, and `blob3` only for a known public documentation slug. `double1`/`double2` hold duration and a context-specific value. Tool-call values are result counts or HTTP status; search-result values are one-based ranks. Raw queries, document contents, session IDs, user identifiers, and unknown requested slugs are not recorded.

### Adoption review

Use the Cloudflare Analytics Engine SQL API to review the last 30 days after the new telemetry has propagated. The tool query shows which agent capabilities are adopted; `document:fetch_doc` is the strongest signal of explicitly requested documentation, while `document:search_result` shows documentation surfaced by searches and its average rank. `list_sections` represents discovery of the catalog, not demand for every document it returns.

```sql
-- Tool adoption and outcome
SELECT
  index1 AS event,
  blob2 AS outcome,
  SUM(_sample_interval) AS calls,
  SUM(_sample_interval * double1) / SUM(_sample_interval) AS average_duration_ms,
  SUM(_sample_interval * double2) / SUM(_sample_interval) AS average_value
FROM docs_mcp_analytics
WHERE timestamp >= NOW() - INTERVAL '30' DAY
  AND index1 IN ('tool:search_docs', 'tool:fetch_doc', 'tool:list_sections')
GROUP BY event, outcome
ORDER BY calls DESC;

-- Documentation agents explicitly fetched: the primary demand signal
SELECT
  blob3 AS document_slug,
  SUM(_sample_interval) AS fetches
FROM docs_mcp_analytics
WHERE timestamp >= NOW() - INTERVAL '30' DAY
  AND index1 = 'document:fetch_doc'
  AND blob3 != ''
GROUP BY document_slug
ORDER BY fetches DESC;

-- Documentation frequently surfaced by searches; lower rank means a stronger match
SELECT
  blob3 AS document_slug,
  SUM(_sample_interval) AS search_results,
  SUM(_sample_interval * double2) / SUM(_sample_interval) AS average_search_rank
FROM docs_mcp_analytics
WHERE timestamp >= NOW() - INTERVAL '30' DAY
  AND index1 = 'document:search_result'
  AND blob3 != ''
GROUP BY document_slug
ORDER BY search_results DESC, average_search_rank ASC;
```

Do not infer unique users or a search-to-fetch conversion rate: the docs MCP is stateless and deliberately records no session or user identifier. The dashboard or SQL review should distinguish low `fetch_doc` volume from no demand before prioritizing documentation changes.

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
