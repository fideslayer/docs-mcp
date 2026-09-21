import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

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
    "npm test",
  ];
  const positions = steps.map((step) => {
    const position = hook.indexOf(step);
    assert.ok(position !== -1, `pre-push hook must run ${step}`);
    return position;
  });

  assert.deepEqual(positions.toSorted((a, b) => a - b), positions);
});
