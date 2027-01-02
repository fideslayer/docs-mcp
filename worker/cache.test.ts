import assert from "node:assert/strict";
import test from "node:test";

import worker from "./index.ts";

const staleIndex = {
  schemaVersion: 1,
  generatedAt: "now",
  source: "test",
  documents: [
    {
      slug: "stale",
      title: "Stale document",
      description: "Cached documentation",
      url: "https://docs.fideslayer.com/stale/",
      markdown: "Cached content.",
    },
  ],
};

const freshIndex = {
  ...staleIndex,
  documents: [
    {
      ...staleIndex.documents[0],
      slug: "fresh",
      title: "Fresh document",
      url: "https://docs.fideslayer.com/fresh/",
    },
  ],
};

function context(): ExecutionContext {
  return {
    passThroughOnException() {},
    waitUntil(_promise: Promise<unknown>) {},
  } as ExecutionContext;
}

function searchRequest(): Request {
  return new Request("https://docs.fideslayer.com/mcp", {
    method: "POST",
    headers: {
      accept: "application/json, text/event-stream",
      "content-type": "application/json",
      "mcp-protocol-version": "2025-11-25",
    },
    body: JSON.stringify({
      jsonrpc: "2.0",
      id: 1,
      method: "tools/call",
      params: { name: "search_docs", arguments: { query: "document" } },
    }),
  });
}

test("refreshes cached documents at the configured expiry boundary", async (t) => {
  const now = 1_800_000_000_000;
  for (const { age, expired } of [
    { age: 999, expired: false },
    { age: 1000, expired: true },
    { age: 1001, expired: true },
  ]) {
    await t.test(`cache age ${age}ms`, async (t) => {
      const cachesBeforeTest = Object.getOwnPropertyDescriptor(globalThis, "caches");
      t.after(() => {
        if (cachesBeforeTest) Object.defineProperty(globalThis, "caches", cachesBeforeTest);
        else Reflect.deleteProperty(globalThis, "caches");
      });
      t.mock.method(Date, "now", () => now);
      const stored: Response[] = [];
      Object.defineProperty(globalThis, "caches", {
        configurable: true,
        value: {
          default: {
            async match() {
              return new Response(JSON.stringify(staleIndex), {
                headers: { "x-docs-fetched-at": String(now - age) },
              });
            },
            async put(_key: unknown, response: Response) {
              stored.push(response);
            },
          },
        },
      });
      const fetch = t.mock.method(globalThis, "fetch", async () => new Response(JSON.stringify(freshIndex)));

      const response = await worker.fetch(searchRequest(), { DOCS_REFRESH_SECONDS: "1" }, context());
      const body = await response.text();

      assert.equal(response.status, 200);
      assert.equal(fetch.mock.calls.length, expired ? 1 : 0, body);
      assert.match(body, expired ? /Fresh document/ : /Stale document/);
      assert.doesNotMatch(body, expired ? /Stale document/ : /Fresh document/);
      assert.equal(stored.length, expired ? 1 : 0, `cache write count for age ${age}ms`);
      if (expired) {
        assert.deepEqual(await stored[0].json(), freshIndex, "refreshed index must be written to the cache");
      }
    });
  }
});

test("refreshes a cached index whose timestamp is unusable", async (t) => {
  const cachesBeforeTest = globalThis.caches;
  for (const timestamp of ["Infinity", "not-a-number", String(Date.now() + 301_000)]) {
    await t.test(timestamp, async () => {
      const cache = {
        async match() {
          return new Response(JSON.stringify(staleIndex), {
            headers: { "x-docs-fetched-at": timestamp },
          });
        },
        async put() {},
      };
      Object.defineProperty(globalThis, "caches", {
        configurable: true,
        value: { default: cache },
      });

      const fetch = t.mock.method(globalThis, "fetch", async () => new Response(JSON.stringify(freshIndex)));

      const response = await worker.fetch(searchRequest(), {}, context());
      const body = await response.text();

      assert.equal(response.status, 200);
      assert.equal(fetch.mock.calls.length, 1, body);
      assert.match(body, /Fresh document/);
    });
  }
  t.after(() => Object.defineProperty(globalThis, "caches", { configurable: true, value: cachesBeforeTest }));
});

test("serves a fresh docs index when the cache lookup fails", async (t) => {
  const cachesBeforeTest = globalThis.caches;
  const cache = {
    async match() {
      throw new Error("cache unavailable");
    },
    async put() {},
  };
  Object.defineProperty(globalThis, "caches", {
    configurable: true,
    value: { default: cache },
  });
  t.after(() => Object.defineProperty(globalThis, "caches", { configurable: true, value: cachesBeforeTest }));

  const error = t.mock.method(console, "error", () => {});
  const fetch = t.mock.method(globalThis, "fetch", async () => new Response(JSON.stringify(freshIndex)));

  const response = await worker.fetch(searchRequest(), {}, context());
  const body = await response.text();

  assert.equal(response.status, 200);
  assert.equal(fetch.mock.calls.length, 1, body);
  assert.match(body, /Fresh document/);
  assert.equal(error.mock.calls.length, 1);
  assert.equal(error.mock.calls[0].arguments[0], "docs index cache lookup failed");
  assert.ok(error.mock.calls[0].arguments[1] instanceof Error);
});

test("refreshes a fresh cached index when its body is malformed", async (t) => {
  const cachesBeforeTest = globalThis.caches;
  const cache = {
    async match() {
      return new Response("{", {
        headers: { "x-docs-fetched-at": String(Date.now()) },
      });
    },
    async put() {},
  };
  Object.defineProperty(globalThis, "caches", {
    configurable: true,
    value: { default: cache },
  });
  t.after(() => Object.defineProperty(globalThis, "caches", { configurable: true, value: cachesBeforeTest }));

  const error = t.mock.method(console, "error", () => {});
  const fetch = t.mock.method(globalThis, "fetch", async () => new Response(JSON.stringify(freshIndex)));

  const response = await worker.fetch(searchRequest(), {}, context());
  const body = await response.text();

  assert.equal(response.status, 200);
  assert.equal(fetch.mock.calls.length, 1, body);
  assert.match(body, /Fresh document/);
  assert.equal(error.mock.calls.length, 1);
  assert.equal(error.mock.calls[0].arguments[0], "docs index cached value is invalid");
  assert.ok(error.mock.calls[0].arguments[1] instanceof Error);
});

test("serves a freshly fetched index when writing it to the cache fails", async (t) => {
  const cachesBeforeTest = globalThis.caches;
  const error = t.mock.method(console, "error", () => {});
  const cache = {
    async match() {
      return undefined;
    },
    async put() {
      throw new Error("cache unavailable");
    },
  };
  Object.defineProperty(globalThis, "caches", {
    configurable: true,
    value: { default: cache },
  });
  t.after(() => Object.defineProperty(globalThis, "caches", { configurable: true, value: cachesBeforeTest }));

  t.mock.method(globalThis, "fetch", async () => new Response(JSON.stringify(freshIndex)));

  const response = await worker.fetch(searchRequest(), {}, context());
  const body = await response.text();

  assert.equal(response.status, 200);
  assert.match(body, /Fresh document/);
  assert.equal(error.mock.calls.length, 1);
  assert.equal(error.mock.calls[0].arguments[0], "docs index cache write failed");
  assert.ok(error.mock.calls[0].arguments[1] instanceof Error);
});

test("reports a named error when the docs index returns an HTTP failure", async (t) => {
  const cachesBeforeTest = globalThis.caches;
  Object.defineProperty(globalThis, "caches", {
    configurable: true,
    value: { default: { async match() { return undefined; }, async put() {} } },
  });
  t.after(() => Object.defineProperty(globalThis, "caches", { configurable: true, value: cachesBeforeTest }));
  t.mock.method(globalThis, "fetch", async () => new Response("unavailable", { status: 503 }));

  const response = await worker.fetch(searchRequest(), {}, context());

  assert.match(await response.text(), /DocsIndexError: docs index returned HTTP 503/);
});
