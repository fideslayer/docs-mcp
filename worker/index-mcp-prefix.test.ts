import assert from "node:assert/strict";
import test from "node:test";

import worker from "./index.ts";

test("routes the supported /mcp/ prefix to the MCP transport instead of the 404 branch", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const events: string[] = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const env = {
    MCP_ANALYTICS: {
      writeDataPoint(point: { indexes: string[] }) {
        events.push(point.indexes[0]);
      },
    },
  };

  const response = await worker.fetch(
    new Request("https://docs.fideslayer.com/mcp/", {
      method: "POST",
      headers: { "content-type": "application/json", accept: "application/json, text/event-stream" },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "ping" }),
    }),
    env,
    context,
  );

  assert.notEqual(response.status, 404);
  assert.notEqual(await response.text(), "Not found");
  assert.deepEqual(events, ["http:mcp"]);
});
