---
"fideslayer-docs-mcp-worker": patch
---

Set `name` on `DocsIndexError` and `ConfigError`. Logs and tool error text now start with the class name instead of `Error:`. Clients that match the `Error:` prefix in tool error text must match the class name.
