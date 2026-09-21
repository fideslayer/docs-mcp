import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";

const scriptPath = new URL("./install-hooks.sh", import.meta.url).pathname;

test("install-hooks.sh points core.hooksPath at the tracked .githooks directory", () => {
  const repo = mkdtempSync(join(tmpdir(), "docs-mcp-install-hooks-"));
  try {
    execFileSync("git", ["init", "--quiet"], { cwd: repo });

    const output = execFileSync("sh", [scriptPath], { cwd: repo, encoding: "utf8" });

    assert.equal(output.trim(), "Configured Git hooks from .githooks.");
    const hooksPath = execFileSync("git", ["config", "core.hooksPath"], {
      cwd: repo,
      encoding: "utf8",
    });
    assert.equal(hooksPath.trim(), ".githooks");
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
});
