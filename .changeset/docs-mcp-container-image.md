---
"fideslayer-docs-mcp-worker": patch
---

Add a production container image for the native docs MCP service. Accept `http` index URLs for in-network sources only when `DOCS_MCP_ALLOW_HTTP_INDEX=true`; HTTPS stays the default.
