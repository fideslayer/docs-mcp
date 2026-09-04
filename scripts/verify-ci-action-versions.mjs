import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";

const workflowPath = new URL("../.github/workflows/ci.yml", import.meta.url);

function countUses(workflow, action) {
  return workflow.match(new RegExp(`uses: ${action}@v7`, "g"))?.length ?? 0;
}

test("CI uses the documented v7 checkout and Node setup actions", async () => {
  const workflow = await readFile(workflowPath, "utf8");

  assert.equal(countUses(workflow, "actions/checkout"), 3);
  assert.equal(countUses(workflow, "actions/setup-node"), 2);
  assert.doesNotMatch(workflow, /uses: actions\/(?:checkout|setup-node)@v[0-6]/);
});
