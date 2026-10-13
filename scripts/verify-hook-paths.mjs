import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { copyFileSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

const root = new URL("../", import.meta.url);

test("hook verifiers support checkout paths containing URL-escaped characters", () => {
  const checkout = mkdtempSync(join(tmpdir(), "docs-mcp hooks % café-"));
  try {
    mkdirSync(join(checkout, "scripts"));
    mkdirSync(join(checkout, ".githooks"));
    for (const path of [
      "scripts/install-hooks.sh",
      "scripts/verify-install-hooks.mjs",
      "scripts/verify-pre-push-hook.mjs",
      ".githooks/pre-push",
    ]) {
      copyFileSync(new URL(path, root), join(checkout, path));
    }

    const environment = { ...process.env };
    // The child must run its tests, not inherit the parent test-runner context.
    delete environment.NODE_TEST_CONTEXT;
    const result = spawnSync(process.execPath, [
      "--test",
      "--test-reporter=tap",
      join(checkout, "scripts/verify-install-hooks.mjs"),
      join(checkout, "scripts/verify-pre-push-hook.mjs"),
    ], { encoding: "utf8", env: environment });

    assert.ifError(result.error);
    assert.equal(result.status, 0, `${result.stdout}\n${result.stderr}`);
    assert.match(result.stdout, /# tests [1-9]\d*\b/);
  } finally {
    rmSync(checkout, { recursive: true, force: true });
  }
});
