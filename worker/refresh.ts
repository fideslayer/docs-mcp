const DEFAULT_REFRESH_SECONDS = 300;

export function refreshSeconds(value: string | undefined): number {
  if (value === undefined) return DEFAULT_REFRESH_SECONDS;

  if (!/^[1-9]\d*$/.test(value)) {
    throw new Error("invalid DOCS_REFRESH_SECONDS: must be a positive whole number");
  }

  const seconds = Number(value);
  if (!Number.isSafeInteger(seconds)) {
    throw new Error("invalid DOCS_REFRESH_SECONDS: must be a positive whole number");
  }

  return seconds;
}
