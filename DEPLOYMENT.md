# Deployment

## Runtime boundary

The docs MCP is a separately deployed HTTP service. Cloudflare Pages serves the static Astro site; it does not execute this Rust binary.

```text
docs.fideslayer.com/
└── Cloudflare Pages → Astro/Starlight static output

docs.fideslayer.com/mcp
└── docs-mcp container → this service
```

The Worker and Container deployment in `wrangler.jsonc` attaches only the `/mcp*` and `/health` routes to `docs.fideslayer.com`. Cloudflare Pages continues to serve the documentation routes and generated artifacts.

The final public contract is:

```text
GET  https://docs.fideslayer.com/health
POST https://docs.fideslayer.com/mcp
```

The ingress must preserve the MCP `POST` and `GET` behavior and must not buffer, rewrite, or cache MCP session traffic.

## Required runtime configuration

```text
DOCS_MCP_BIND=0.0.0.0:8090
DOCS_INDEX_URL=https://docs.fideslayer.com/docs-index.json
DOCS_REFRESH_SECONDS=300
```

No repository, GitHub, Cloudflare, or product credentials are required by this public docs-only service.

## Release procedure

1. Merge the docs-website change that generates and publishes `docs-index.json`.
2. Verify the artifact is available at `https://docs.fideslayer.com/docs-index.json`.
3. Merge this repository's `main` branch; GitHub Actions builds the Rust image, typechecks the Worker, and runs `wrangler deploy`.
4. Verify `GET https://docs.fideslayer.com/health`.
5. Send MCP `initialize`, `notifications/initialized`, and `tools/list` requests to `https://docs.fideslayer.com/mcp`.
6. Call `search_docs` and verify returned URLs point to `docs.fideslayer.com`.

Do not treat a healthy static website as proof that `/mcp` is deployed. Verify both origins independently.
