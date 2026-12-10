import assert from "node:assert/strict";
import test from "node:test";

import worker from "./index.ts";

test("returns the documented health contract without loading the docs index", async (t) => {
  const fetch = t.mock.method(globalThis, "fetch", async () => {
    throw new Error("health checks must not fetch the docs index");
  });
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
  assert.equal(fetch.mock.calls.length, 0);
  assert.deepEqual(tracked, []);
});

test("records the health analytics payload without affecting the health response", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const points: unknown[] = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const env = {
    MCP_ANALYTICS: {
      writeDataPoint(point: unknown) {
        points.push(point);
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
  assert.deepEqual(points, [
    {
      blobs: ["fideslayer-docs-mcp", "ok", ""],
      doubles: [0, 0],
      indexes: ["http:health"],
    },
  ]);
});

test("accepts a documented MCP initialization request", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const response = await worker.fetch(
    new Request("https://docs.fideslayer.com/mcp", {
      method: "POST",
      headers: {
        accept: "application/json, text/event-stream",
        "content-type": "application/json",
        "mcp-protocol-version": "2025-11-25",
      },
      body: JSON.stringify({
        jsonrpc: "2.0",
        id: 1,
        method: "initialize",
        params: {
          protocolVersion: "2025-11-25",
          capabilities: {},
          clientInfo: { name: "docs-mcp-test", version: "1.0.0" },
        },
      }),
    }),
    {},
    context,
  );

  assert.equal(response.status, 200);
  assert.match(response.headers.get("content-type") ?? "", /^text\/event-stream/);
  assert.equal(response.headers.get("mcp-session-id"), null);
  assert.match(await response.text(), /"protocolVersion":"2025-11-25"/);
  assert.deepEqual(tracked, []);
});

test("advertises every docs tool as read-only without loading the docs index", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const response = await worker.fetch(
    new Request("https://docs.fideslayer.com/mcp", {
      method: "POST",
      headers: {
        accept: "application/json, text/event-stream",
        "content-type": "application/json",
        "mcp-protocol-version": "2025-11-25",
      },
      body: JSON.stringify({ jsonrpc: "2.0", id: 1, method: "tools/list", params: {} }),
    }),
    {},
    context,
  );

  assert.equal(response.status, 200);
  const data = (await response.text()).split("\n").find((line) => line.startsWith("data: "));
  const tools = JSON.parse(data!.slice("data: ".length)).result.tools as Array<{ name: string; annotations?: { readOnlyHint?: boolean } }>;
  assert.deepEqual(tools.map((tool) => tool.name).sort(), ["fetch_doc", "list_sections", "search_docs"]);
  for (const tool of tools) assert.equal(tool.annotations?.readOnlyHint, true, `${tool.name} must be annotated read-only`);
  assert.deepEqual(tracked, []);
});

test("ignores an incoming MCP session header for the stateless transport", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const response = await worker.fetch(
    new Request("https://docs.fideslayer.com/mcp", {
      method: "POST",
      headers: {
        accept: "application/json, text/event-stream",
        "content-type": "application/json",
        "mcp-protocol-version": "2025-11-25",
        "mcp-session-id": "client-provided-session",
      },
      body: JSON.stringify({
        jsonrpc: "2.0",
        id: 2,
        method: "initialize",
        params: {
          protocolVersion: "2025-11-25",
          capabilities: {},
          clientInfo: { name: "docs-mcp-test", version: "1.0.0" },
        },
      }),
    }),
    {},
    context,
  );

  assert.equal(response.status, 200);
  assert.match(response.headers.get("content-type") ?? "", /^text\/event-stream/);
  assert.equal(response.headers.get("mcp-session-id"), null);
  assert.match(await response.text(), /"protocolVersion":"2025-11-25"/);
  assert.deepEqual(tracked, []);
});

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

test("rejects a fractional search limit before loading the docs index", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const response = await worker.fetch(
    new Request("https://docs.fideslayer.com/mcp", {
      method: "POST",
      headers: {
        accept: "application/json, text/event-stream",
        "content-type": "application/json",
        "mcp-protocol-version": "2025-11-25",
      },
      body: JSON.stringify({
        jsonrpc: "2.0",
        id: 3,
        method: "tools/call",
        params: { name: "search_docs", arguments: { query: "flow", limit: 1.5 } },
      }),
    }),
    {},
    context,
  );

  assert.equal(response.status, 200);
  assert.match(response.headers.get("content-type") ?? "", /^text\/event-stream/);
  assert.match(await response.text(), /Invalid arguments/);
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

test("records rejected non-MCP routes in analytics", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const points: unknown[] = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const env = {
    MCP_ANALYTICS: {
      writeDataPoint(point: unknown) {
        points.push(point);
      },
    },
  };

  const response = await worker.fetch(new Request("https://docs.fideslayer.com/unexpected"), env, context);

  assert.equal(response.status, 404);
  assert.equal(await response.text(), "Not found");
  assert.equal(tracked.length, 1);
  await assert.doesNotReject(tracked[0]);
  assert.deepEqual(points, [
    {
      blobs: ["fideslayer-docs-mcp", "not_found", ""],
      doubles: [0, 0],
      indexes: ["http:other"],
    },
  ]);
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

test("records MCP prefix-boundary rejections in analytics", async () => {
  const tracked: Array<Promise<unknown>> = [];
  const points: unknown[] = [];
  const context = {
    passThroughOnException() {},
    waitUntil(promise: Promise<unknown>) {
      tracked.push(promise);
    },
  } as ExecutionContext;
  const env = {
    MCP_ANALYTICS: {
      writeDataPoint(point: unknown) {
        points.push(point);
      },
    },
  };

  const response = await worker.fetch(new Request("https://docs.fideslayer.com/mcpish"), env, context);

  assert.equal(response.status, 404);
  assert.equal(await response.text(), "Not found");
  assert.equal(tracked.length, 1);
  await assert.doesNotReject(tracked[0]);
  assert.deepEqual(points, [
    {
      blobs: ["fideslayer-docs-mcp", "not_found", ""],
      doubles: [0, 0],
      indexes: ["http:other"],
    },
  ]);
});

test("returns the documented health contract even when analytics writeDataPoint throws synchronously", async (t) => {
  const tracked: Array<Promise<unknown>> = [];
  const error = t.mock.method(console, "error", () => {});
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
  assert.equal(error.mock.calls.length, 1);
  assert.equal(error.mock.calls[0].arguments[0], "analytics write failed");
  assert.ok(error.mock.calls[0].arguments[1] instanceof Error);
});

test("returns the documented health contract when analytics writeDataPoint rejects asynchronously", async (t) => {
  const tracked: Array<Promise<unknown>> = [];
  const error = t.mock.method(console, "error", () => {});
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
  assert.equal(error.mock.calls.length, 1);
  assert.equal(error.mock.calls[0].arguments[0], "analytics write failed");
  assert.ok(error.mock.calls[0].arguments[1] instanceof Error);
});
