import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const workflowPath = new URL("../.github/workflows/ci.yml", import.meta.url);
const cargoTomlPath = new URL("../Cargo.toml", import.meta.url);

function actionVersions(workflow, action) {
  return [...workflow.matchAll(new RegExp(`uses: ${action}@([^\\s]+)`, "g"))].map((match) => match[1]);
}

test("CI uses the documented v7 checkout and Node setup actions", async () => {
  const workflow = await readFile(workflowPath, "utf8");

  for (const action of ["actions/checkout", "actions/setup-node"]) {
    const versions = actionVersions(workflow, action);
    assert.ok(versions.length > 0, `CI must use ${action}`);
    assert.deepEqual(versions, Array(versions.length).fill("v7"));
  }
});

test("CI Rust toolchain honors the package MSRV", async () => {
  const [cargoToml, workflow] = await Promise.all([
    readFile(cargoTomlPath, "utf8"),
    readFile(workflowPath, "utf8"),
  ]);
  const msrv = cargoToml.match(/^rust-version = "(\d+\.\d+)"$/m)?.[1];
  const toolchain = workflow.match(/toolchain: (\d+\.\d+)\.\d+/)?.[1];

  assert.ok(msrv, "Cargo.toml must declare a Rust MSRV");
  assert.ok(toolchain, "CI must pin a Rust toolchain");
  assert.equal(toolchain, msrv);
});

test("CI treats Rust documentation warnings as failures", async () => {
  const workflow = await readFile(workflowPath, "utf8");

  assert.match(
    workflow,
    /run: RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items/,
  );
});

test("CI Worker job runs the complete Worker validation pipeline", async () => {
  const workflow = await readFile(workflowPath, "utf8");
  const workerJob = workflow.match(/  worker:\n(?<body>[\s\S]+?)\n  deploy:/)?.groups?.body;

  assert.ok(workerJob, "CI must define a Worker job before deployment.");
  const steps = [
    "run: npm ci",
    "run: npm run typecheck",
    "run: npm run test:worker-config",
    "run: npm run test:ci-actions",
    "run: npm run test:pre-push-hook",
    "run: npm run test:install-hooks",
  ];
  const positions = steps.map((step) => {
    const position = workerJob.indexOf(step);
    assert.ok(position !== -1, `Worker CI must run ${step}.`);
    return position;
  });

  assert.deepEqual(positions.toSorted((a, b) => a - b), positions);
});
