---
"fideslayer-docs-mcp-worker": patch
---

Type docs index and config failures in the worker with dedicated error classes (`DocsIndexError`, `ConfigError`) so each failure kind has its own code. Error messages are unchanged.
