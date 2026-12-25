import { ConfigError } from "./errors.ts";

const DEFAULT_REFRESH_SECONDS = 300;
const MAX_REFRESH_SECONDS = Math.floor(Number.MAX_SAFE_INTEGER / 1000);

export function refreshSeconds(value: string | undefined): number {
  if (value === undefined) return DEFAULT_REFRESH_SECONDS;

  if (!/^[1-9]\d*$/.test(value)) {
    throw new ConfigError("invalid_refresh_seconds", "invalid DOCS_REFRESH_SECONDS: must be a positive whole number");
  }

  const seconds = Number(value);
  if (!Number.isSafeInteger(seconds) || seconds > MAX_REFRESH_SECONDS) {
    throw new ConfigError("invalid_refresh_seconds", "invalid DOCS_REFRESH_SECONDS: must be a positive whole number");
  }

  return seconds;
}
