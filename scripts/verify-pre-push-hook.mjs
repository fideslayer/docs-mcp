import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { chmodSync, mkdirSync, mkdtempSync, readFileSync, realpathSync, rmSync, symlinkSync, writeFileSync } from "node:fs";
import { readFile } from "node:fs/promises";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { fileURLToPath } from "node:url";

const hookPath = new URL("../.githooks/pre-push", import.meta.url);

test("pre-push hook fails immediately when a validation command fails", async () => {
  const hook = await readFile(hookPath, "utf8");

  assert.match(hook, /^#!\/usr\/bin\/env sh\nset -eu\n/);
});

test("pre-push hook runs both the Rust and Worker validation pipelines in order", async () => {
  const hook = await readFile(hookPath, "utf8");

  const steps = [
    "cargo fmt --all -- --check",
    "cargo nextest run --locked",
    "cargo clippy --locked --all-targets --all-features -- -D warnings",
    "RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items",
    "npm test",
  ];
  const positions = steps.map((step) => {
    const position = hook.indexOf(step);
    assert.ok(position !== -1, `pre-push hook must run ${step}`);
    return position;
  });

  assert.deepEqual(positions.toSorted((a, b) => a - b), positions);
});

function verifyHookExecution(failArgs, expectedCommands) {
  const repo = mkdtempSync(join(tmpdir(), "docs-mcp-pre-push-"));
  const nestedDirectory = join(repo, "nested", "directory");
  const binDirectory = join(repo, "bin");
  const commandLog = join(repo, "commands.log");
  const resolvedRepo = realpathSync(repo);
  const fixtureEnvironment = { ...process.env };
  for (const variable of execFileSync("git", ["rev-parse", "--local-env-vars"], { encoding: "utf8" })
    .trim()
    .split("\n")) {
    delete fixtureEnvironment[variable];
  }
  const commandStub = `#!/usr/bin/env sh\nprintf '%s:%s\\n' "${"${0##*/}"}" "$PWD" >> "$PRE_PUSH_COMMAND_LOG"\nif [ "$*" = "$PRE_PUSH_FAIL_ARGS" ]; then exit 17; fi\n`;
  try {
    execFileSync("git", ["init", "--quiet"], { cwd: repo, env: fixtureEnvironment });
    mkdirSync(nestedDirectory, { recursive: true });
    mkdirSync(binDirectory);
    for (const command of ["cargo", "cargo-deny", "npm"]) {
      const commandPath = join(binDirectory, command);
      writeFileSync(commandPath, commandStub);
      chmodSync(commandPath, 0o755);
    }

    const result = spawnSync("sh", [fileURLToPath(hookPath)], {
      cwd: nestedDirectory,
      encoding: "utf8",
      env: {
        ...fixtureEnvironment,
        PATH: `${binDirectory}:${fixtureEnvironment.PATH}`,
        PRE_PUSH_COMMAND_LOG: commandLog,
        PRE_PUSH_FAIL_ARGS: failArgs,
      },
    });

    assert.ifError(result.error);
    assert.equal(result.status, failArgs ? 17 : 0, result.stderr);
    assert.deepEqual(readFileSync(commandLog, "utf8").trim().split("\n"),
      expectedCommands.map((command) => `${command}:${resolvedRepo}`));
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
}

test("pre-push hook runs validation from the repository root when invoked from a nested directory", () => {
  verifyHookExecution("", ["cargo", "cargo", "cargo", "cargo", "cargo", "npm"]);
});

for (const [failArgs, expectedCommands] of [
  ["fmt --all -- --check", ["cargo"]],
  ["nextest run --locked", ["cargo", "cargo"]],
  ["clippy --locked --all-targets --all-features -- -D warnings", ["cargo", "cargo", "cargo"]],
  ["test", ["cargo", "cargo", "cargo", "cargo", "cargo", "npm"]],
]) {
  test(`pre-push hook stops when ${failArgs} fails`, () => {
    verifyHookExecution(failArgs, expectedCommands);
  });
}

test("pre-push hook fails with an install message when cargo-deny is missing", () => {
  const repo = mkdtempSync(join(tmpdir(), "docs-mcp-pre-push-"));
  const binDirectory = join(repo, "bin");
  const commandLog = join(repo, "commands.log");
  const resolvedRepo = realpathSync(repo);
  const fixtureEnvironment = { ...process.env };
  for (const variable of execFileSync("git", ["rev-parse", "--local-env-vars"], { encoding: "utf8" })
    .trim()
    .split("\n")) {
    delete fixtureEnvironment[variable];
  }
  const commandStub = `#!/usr/bin/env sh\nprintf '%s:%s\\n' "${"${0##*/}"}" "$PWD" >> "$PRE_PUSH_COMMAND_LOG"\n`;
  try {
    execFileSync("git", ["init", "--quiet"], { cwd: repo, env: fixtureEnvironment });
    mkdirSync(binDirectory);
    // shortcut: links only git, since git lives outside /usr/bin and /bin on NixOS
    symlinkSync(execFileSync("sh", ["-c", "command -v git"], { encoding: "utf8" }).trim(), join(binDirectory, "git"));
    for (const command of ["cargo", "npm"]) {
      const commandPath = join(binDirectory, command);
      writeFileSync(commandPath, commandStub);
      chmodSync(commandPath, 0o755);
    }

    const result = spawnSync("sh", [fileURLToPath(hookPath)], {
      cwd: repo,
      encoding: "utf8",
      env: {
        ...fixtureEnvironment,
        PATH: `${binDirectory}:/usr/bin:/bin`,
        PRE_PUSH_COMMAND_LOG: commandLog,
      },
    });

    assert.notEqual(result.status, 0, "pre-push hook must fail when cargo-deny is missing");
    assert.match(result.stderr, /cargo-deny is not installed\. Install it with: cargo install cargo-deny --locked/);
    assert.deepEqual(readFileSync(commandLog, "utf8").trim().split("\n"), [
      `cargo:${resolvedRepo}`,
      `cargo:${resolvedRepo}`,
      `cargo:${resolvedRepo}`,
      `cargo:${resolvedRepo}`,
    ]);
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
});

test("pre-push hook calls only commands the fixture stubs", () => {
  const repo = mkdtempSync(join(tmpdir(), "docs-mcp-pre-push-"));
  const binDirectory = join(repo, "bin");
  const commandLog = join(repo, "commands.log");
  const resolvedRepo = realpathSync(repo);
  const fixtureEnvironment = { ...process.env };
  for (const variable of execFileSync("git", ["rev-parse", "--local-env-vars"], { encoding: "utf8" })
    .trim()
    .split("\n")) {
    delete fixtureEnvironment[variable];
  }
  const commandStub = `#!/usr/bin/env sh\nprintf '%s:%s\\n' "${"${0##*/}"}" "$PWD" >> "$PRE_PUSH_COMMAND_LOG"\n`;
  const systemCommand = (command) => execFileSync("sh", ["-c", `command -v ${command}`], { encoding: "utf8" }).trim();
  try {
    execFileSync("git", ["init", "--quiet"], { cwd: repo, env: fixtureEnvironment });
    mkdirSync(binDirectory);
    // shortcut: links only git and sh; the hook must reach every other command through a stub
    symlinkSync(systemCommand("git"), join(binDirectory, "git"));
    symlinkSync(systemCommand("sh"), join(binDirectory, "sh"));
    for (const command of ["cargo", "cargo-deny", "npm"]) {
      const commandPath = join(binDirectory, command);
      writeFileSync(commandPath, commandStub);
      chmodSync(commandPath, 0o755);
    }

    const result = spawnSync(systemCommand("sh"), [fileURLToPath(hookPath)], {
      cwd: repo,
      encoding: "utf8",
      env: {
        ...fixtureEnvironment,
        PATH: binDirectory,
        PRE_PUSH_COMMAND_LOG: commandLog,
      },
    });

    assert.ifError(result.error);
    assert.equal(result.status, 0, result.stderr);
    assert.deepEqual(readFileSync(commandLog, "utf8").trim().split("\n"), [
      ...Array(5).fill(`cargo:${resolvedRepo}`),
      `npm:${resolvedRepo}`,
    ]);
  } finally {
    rmSync(repo, { recursive: true, force: true });
  }
});
