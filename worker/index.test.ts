import assert from "node:assert/strict";
import test from "node:test";

import worker from "./index.ts";

test("returns the documented health contract without loading the docs index", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;

  const response = await worker.fetch(new Request("https://docs.fideslayer.com/health"), {}, context);

  assert.equal(response.status, 200);
  assert.equal(response.headers.get("content-type"), "application/json; charset=utf-8");
  assert.deepEqual(await response.json(), {
    endpoint: "/mcp",
    service: "fideslayer-docs-mcp",
    status: "ok",
  });
  assert.deepEqual(tracked, []);
});

test("rejects non-MCP paths without loading the docs index", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;

  const response = await worker.fetch(new Request("https://docs.fideslayer.com/unexpected"), {}, context);

  assert.equal(response.status, 404);
  assert.equal(await response.text(), "Not found");
  assert.deepEqual(tracked, []);
});

test("rejects paths that merely start with /mcp without the supported prefix", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;

  const response = await worker.fetch(new Request("https://docs.fideslayer.com/mcpish"), {}, context);

  assert.equal(response.status, 404);
  assert.equal(await response.text(), "Not found");
  assert.deepEqual(tracked, []);
});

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

test("returns the documented health contract even when analytics writeDataPoint throws synchronously", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const env = {
    MCP_ANALYTICS: {
      writeDataPoint() {
        throw new Error("analytics engine unavailable");
      },
    },
  };

  const response = await worker.fetch(new Request("https://docs.fideslayer.com/health"), env, context);

  assert.equal(response.status, 200);
  assert.equal(response.headers.get("content-type"), "application/json; charset=utf-8");
  assert.deepEqual(await response.json(), {
    endpoint: "/mcp",
    service: "fideslayer-docs-mcp",
    status: "ok",
  });
  assert.deepEqual(tracked, []);
});

test("returns the documented health contract when analytics writeDataPoint rejects asynchronously", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const env = {
    MCP_ANALYTICS: {
      writeDataPoint() {
        return Promise.reject(new Error("analytics engine unavailable"));
      },
    },
  };

  const response = await worker.fetch(new Request("https://docs.fideslayer.com/health"), env, context);

  assert.equal(response.status, 200);
  assert.deepEqual(await response.json(), {
    endpoint: "/mcp",
    service: "fideslayer-docs-mcp",
    status: "ok",
  });
  assert.equal(tracked.length, 1);
  await assert.doesNotReject(tracked[0]);
});
