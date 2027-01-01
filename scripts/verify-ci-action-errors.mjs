// Typed failures for verify-ci-action-versions.mjs. Every validation message lives here.
import { runCode } from "./run-code.mjs";

export class CiActionError extends Error {
  constructor(kind, message) {
    super(message);
    this.name = "CiActionError";
    this.kind = kind;
  }
}

// Each entry: [message, next step]. Every failure prints a run code and the next step.
const messages = new Map([
  ["no_actions", [() => "CI must use at least one action.", "add at least one allowed action to ci.yml."]],
  ["action_outside_policy", [(reference) => `${reference} is outside the org Actions policy.`, "pin an allowed action to a full commit SHA in ci.yml."]],
  ["msrv_missing", [() => "Cargo.toml must declare a Rust MSRV.", "add rust-version = \"X.Y\" to Cargo.toml."]],
  ["toolchain_missing", [() => "CI must pin a Rust toolchain.", "add rustup toolchain install X.Y.Z to ci.yml."]],
  ["toolchain_msrv_mismatch", [({ toolchain, msrv }) => `CI Rust toolchain ${toolchain} must match MSRV ${msrv}.`, "set the ci.yml toolchain to the Cargo.toml MSRV."]],
  ["rustdoc_warnings_not_denied", [() => "CI must run cargo doc with RUSTDOCFLAGS='-D warnings'.", "update the cargo doc step in ci.yml."]],
  ["worker_job_missing", [() => "CI must define a Worker job before deployment.", "add a worker job to ci.yml before the deploy job."]],
  ["worker_step_missing", [(step) => `Worker CI must run ${step}.`, "add the missing step to the worker job in ci.yml."]],
  ["worker_steps_out_of_order", [() => "Worker CI steps must run in the documented order.", "move the worker job steps into the documented order in ci.yml."]],
]);

export function ciError(kind, detail) {
  const [describe, nextStep] = messages.get(kind);
  const message = `${describe(detail)} Run code: ${runCode()}. Next step: ${nextStep}`;
  return new CiActionError(kind, message);
}
