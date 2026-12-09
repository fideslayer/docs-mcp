import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const scriptPath = fileURLToPath(new URL("./install-hooks.sh", import.meta.url));

test("install-hooks.sh points core.hooksPath at the tracked .githooks directory from a nested directory", () => {
  const repo = mkdtempSync(join(tmpdir(), "docs-mcp-install-hooks-"));
  const nestedDirectory = join(repo, "nested", "directory");
  const fixtureEnvironment = { ...process.env };
  for (const variable of execFileSync("git", ["rev-parse", "--local-env-vars"], { encoding: "utf8" })
    .trim()
    .split("\n")) {
    delete fixtureEnvironment[variable];
  }
  try {
    execFileSync("git", ["init", "--quiet"], { cwd: repo, env: fixtureEnvironment });
    mkdirSync(nestedDirectory, { recursive: true });

    const output = execFileSync("sh", [scriptPath], {
      cwd: nestedDirectory,
      env: fixtureEnvironment,
      encoding: "utf8",
    });

    assert.equal(output.trim(), "Configured Git hooks from .githooks.");
    const hooksPath = execFileSync("git", ["config", "core.hooksPath"], {
      cwd: repo,
      env: fixtureEnvironment,
      encoding: "utf8",
    });
    assert.equal(hooksPath.trim(), ".githooks");
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
});
