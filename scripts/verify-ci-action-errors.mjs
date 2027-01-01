// Typed failures for verify-ci-action-versions.mjs. Every validation message lives here.

export class CiActionError extends Error {
  constructor(kind, message) {
    super(message);
    this.name = "CiActionError";
    this.kind = kind;
  }
}

const messages = new Map([
  ["no_actions", () => "CI must use at least one action"],
  ["action_outside_policy", (reference) => `${reference} is outside the org Actions policy`],
  ["msrv_missing", () => "Cargo.toml must declare a Rust MSRV"],
  ["toolchain_missing", () => "CI must pin a Rust toolchain"],
  ["toolchain_msrv_mismatch", ({ toolchain, msrv }) => `CI Rust toolchain ${toolchain} must match MSRV ${msrv}`],
  ["rustdoc_warnings_not_denied", () => "CI must run cargo doc with RUSTDOCFLAGS='-D warnings'"],
  ["worker_job_missing", () => "CI must define a Worker job before deployment."],
  ["worker_step_missing", (step) => `Worker CI must run ${step}.`],
  ["worker_steps_out_of_order", () => "Worker CI steps must run in the documented order."],
]);

export function ciError(kind, detail) {
  return new CiActionError(kind, messages.get(kind)(detail));
}
