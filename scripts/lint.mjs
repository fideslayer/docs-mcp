import { spawnSync } from "node:child_process";
import { runCode } from "./run-code.mjs";

// Run ESLint on the repo with the flags from package.json. Keep its exit code; add a run code and next step on failure.
const result = spawnSync("eslint", [".", ...process.argv.slice(2)], {
  stdio: "inherit",
  shell: process.platform === "win32",
});

if (result.error) throw result.error;

if (result.status !== 0) {
  console.error(
    `Lint failed. Run code: ${runCode()}. Next step: fix the ESLint warnings or errors listed above, then run npm run lint again.`,
  );
}

process.exitCode = result.status ?? 1;
