// Typed errors for the docs MCP worker. Each failure kind has its own code so callers can
// branch on `kind` instead of parsing messages. `name` is the class name, so logs and tool
// errors (`String(error)`) start with it. Messages are unchanged.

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
    this.name = "DocsIndexError";
  }
}

export class ConfigError extends Error {
  readonly kind: ConfigErrorKind;

  constructor(kind: ConfigErrorKind, message: string) {
    super(message);
    this.kind = kind;
    this.name = "ConfigError";
  }
}
