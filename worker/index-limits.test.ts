import assert from "node:assert/strict";
import test from "node:test";

import worker from "./index.ts";

function mcpRequest(body: unknown): Request {
  return new Request("https://docs.fideslayer.com/mcp", {
    method: "POST",
    headers: {
      accept: "application/json, text/event-stream",
      "content-type": "application/json",
      "mcp-protocol-version": "2025-11-25",
    },
    body: JSON.stringify(body),
  });
}

function trackingContext(tracked: Array<Promise<unknown>>): ExecutionContext {
  return {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
}

// Reads the limit bounds from the search_docs schema so the test follows schema changes.
async function searchLimitBounds(): Promise<{ minimum: number; maximum: number }> {
  const response = await worker.fetch(
    mcpRequest({ jsonrpc: "2.0", id: 1, method: "tools/list", params: {} }),
    {},
    trackingContext([]),
  );
  const data = (await response.text()).split("\n").find((line) => line.startsWith("data: "));
  const tools = JSON.parse(data!.slice("data: ".length)).result.tools as Array<{
    name: string;
    inputSchema: { properties: { limit: { minimum: number; maximum: number } } };
  }>;
  return tools.find((tool) => tool.name === "search_docs")!.inputSchema.properties.limit;
}

test("rejects out-of-range search limits before loading the docs index", async (t) => {
  const { minimum, maximum } = await searchLimitBounds();

  for (const limit of [minimum - 1, maximum + 1]) {
    await t.test(`limit ${limit}`, async () => {
      const tracked: Array<Promise<unknown>> = [];
      const response = await worker.fetch(
        mcpRequest({
          jsonrpc: "2.0",
          id: 2,
          method: "tools/call",
          params: { name: "search_docs", arguments: { query: "flow", limit } },
        }),
        {},
        trackingContext(tracked),
      );

      assert.equal(response.status, 200, `limit ${limit}`);
      assert.match(response.headers.get("content-type") ?? "", /^text\/event-stream/, `limit ${limit}`);
      assert.match(await response.text(), /Invalid arguments/, `limit ${limit} must be rejected`);
      assert.deepEqual(tracked, [], `limit ${limit} must not load the docs index`);
    });
  }
});
