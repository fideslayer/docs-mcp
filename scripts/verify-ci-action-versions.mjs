import { readFile } from "node:fs/promises";
import test from "node:test";
import { ciError } from "./verify-ci-action-errors.mjs";

const workflowPath = new URL("../.github/workflows/ci.yml", import.meta.url);
const cargoTomlPath = new URL("../Cargo.toml", import.meta.url);

test("CI uses only org-allowed actions pinned to full commit SHAs", async () => {
  const workflow = await readFile(workflowPath, "utf8");
  const uses = [...workflow.matchAll(/uses:\s*(\S+)/g)].map((match) => match[1]);

  if (uses.length === 0) throw ciError("no_actions");
  for (const ref of uses) {
    if (!/^(actions|docker|google-github-actions|opentofu)\/[^@\s]+@[0-9a-f]{40}$/.test(ref)) {
      throw ciError("action_outside_policy", ref);
    }
  }
});

test("CI Rust toolchain honors the package MSRV", async () => {
  const [cargoToml, workflow] = await Promise.all([
    readFile(cargoTomlPath, "utf8"),
    readFile(workflowPath, "utf8"),
  ]);
  const msrv = cargoToml.match(/^rust-version = "(\d+\.\d+)"$/m)?.[1];
  const toolchain = workflow.match(/rustup toolchain install (\d+\.\d+)\.\d+/)?.[1];

  if (!msrv) throw ciError("msrv_missing");
  if (!toolchain) throw ciError("toolchain_missing");
  if (toolchain !== msrv) throw ciError("toolchain_msrv_mismatch", { toolchain, msrv });
});

test("CI treats Rust documentation warnings as failures", async () => {
  const workflow = await readFile(workflowPath, "utf8");

  if (!/run: RUSTDOCFLAGS='-D warnings' cargo doc --locked --no-deps --document-private-items/.test(workflow)) {
    throw ciError("rustdoc_warnings_not_denied");
  }
});

test("CI Worker job runs the complete Worker validation pipeline", async () => {
  const workflow = await readFile(workflowPath, "utf8");
  const workerJob = workflow.match(/  worker:\n(?<body>[\s\S]+?)\n  deploy:/)?.groups?.body;

  if (!workerJob) throw ciError("worker_job_missing");
  const steps = [
    "run: npm ci",
    "run: npm run lint",
    "run: npm run typecheck",
    "run: npm run test:worker-config",
    "run: npm run test:ci-actions",
  ];
  const positions = steps.map((step) => {
    const position = workerJob.indexOf(step);
    if (position === -1) throw ciError("worker_step_missing", step);
    return position;
  });

  if (positions.some((position, index) => index > 0 && position < positions[index - 1])) {
    throw ciError("worker_steps_out_of_order");
  }
});
