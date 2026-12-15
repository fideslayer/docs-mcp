import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const scriptPath = fileURLToPath(new URL("./install-hooks.sh", import.meta.url));

// Older Git versions do not know --local-env-vars; these are its usual repository-local variables.
const fallbackLocalGitVariables = ["GIT_ALTERNATE_OBJECT_DIRECTORIES", "GIT_COMMON_DIR", "GIT_DIR", "GIT_INDEX_FILE", "GIT_OBJECT_DIRECTORY", "GIT_WORK_TREE"];

function localGitVariables() {
  try {
    return execFileSync("git", ["rev-parse", "--local-env-vars"], { encoding: "utf8" }).trim().split("\n");
  } catch {
    return fallbackLocalGitVariables;
  }
}

// Removes inherited Git state and points HOME at the fixture so the user's global config cannot leak in.
function isolatedGitEnvironment(home) {
  const environment = { ...process.env };
  for (const variable of [...localGitVariables(), ...Object.keys(environment).filter((name) => name.startsWith("GIT_CONFIG"))]) {
    delete environment[variable];
  }
  return { ...environment, HOME: home, GIT_CONFIG_NOSYSTEM: "1" };
}

test("install-hooks.sh points core.hooksPath at the tracked .githooks directory from a nested directory", () => {
  const repo = mkdtempSync(join(tmpdir(), "docs-mcp-install-hooks-"));
  const nestedDirectory = join(repo, "nested", "directory");
  const fixtureEnvironment = isolatedGitEnvironment(repo);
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
