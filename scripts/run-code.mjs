import { randomUUID } from "node:crypto";

// Run code ties a failure to one CI run. Local runs get a short random id.
export function runCode() {
  const { GITHUB_RUN_ID } = process.env;
  return GITHUB_RUN_ID || `local-${randomUUID().slice(0, 8)}`;
}
