// Typed errors for the docs MCP worker. Each failure kind has its own code so callers can
// branch on `kind` instead of parsing messages. Messages are kept byte-for-byte identical to
// the previous bare `new Error(string)` throws, so tool output does not change.

export type DocsIndexErrorKind =
  | "not_object"
  | "unsupported_schema"
  | "invalid_metadata"
  | "invalid_document"
  | "duplicate_slug"
  | "http_status";

export type ConfigErrorKind = "invalid_refresh_seconds";

export class DocsIndexError extends Error {
  readonly kind: DocsIndexErrorKind;

  constructor(kind: DocsIndexErrorKind, message: string) {
    super(message);
    this.kind = kind;
  }
}

export class ConfigError extends Error {
  readonly kind: ConfigErrorKind;

  constructor(kind: ConfigErrorKind, message: string) {
    super(message);
    this.kind = kind;
  }
}
