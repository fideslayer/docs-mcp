# Deployment

## Runtime boundary

The docs MCP is a separately deployed HTTP service. Cloudflare Pages serves the static Astro site; it does not execute this Rust binary.

```text
docs.fideslayer.com/
└── Cloudflare Pages → Astro/Starlight static output

docs.fideslayer.com/mcp
└── native Cloudflare Worker → this service
```

The native Cloudflare Worker in `wrangler.jsonc` attaches only the `/mcp*` and `/health` routes to `docs.fideslayer.com`. Cloudflare Pages continues to serve the documentation routes and generated artifacts.

The final public contract is:

```text
GET  https://docs.fideslayer.com/health
POST https://docs.fideslayer.com/mcp
```

The ingress must preserve the MCP `POST` and `GET` behavior and must not buffer, rewrite, or cache MCP session traffic.

The Worker reads `DOCS_INDEX_URL` (defaulting to `https://docs.fideslayer.com/docs-index.json`) and caches a validated index through the Cloudflare Cache API. No container runtime or application listener configuration is required.

## Release procedure

1. Merge the docs-website change that generates and publishes `docs-index.json`.
2. Verify the artifact is available at `https://docs.fideslayer.com/docs-index.json`.
3. Merge this repository's `main` branch; GitHub Actions typechecks the Worker and runs `wrangler deploy`.
4. Verify `GET https://docs.fideslayer.com/health`.
5. Send MCP `initialize`, `notifications/initialized`, and `tools/list` requests to `https://docs.fideslayer.com/mcp`.
6. Call `search_docs` and verify returned URLs point to `docs.fideslayer.com`.

Do not treat a healthy static website as proof that `/mcp` is deployed. Verify both origins independently.
