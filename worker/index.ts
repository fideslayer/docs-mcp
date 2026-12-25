import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { WebStandardStreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/webStandardStreamableHttp.js";
import { z } from "zod";

import { DocsIndexError } from "./errors.ts";
import { validateIndex, type DocsIndex, type Document } from "./index-validation.ts";
import { refreshSeconds } from "./refresh.ts";
import { searchDocuments } from "./search.ts";

interface Env {
  MCP_ANALYTICS?: AnalyticsEngineDataset;
  DOCS_INDEX_URL?: string;
  DOCS_REFRESH_SECONDS?: string;
}

const DEFAULT_INDEX_URL = "https://docs.fideslayer.com/docs-index.json";
type WaitUntil = (promise: Promise<unknown>) => void;

function track(
  env: Env,
  waitUntil: WaitUntil,
  event: string,
  status: string,
  durationMs = 0,
  value = 0,
  documentSlug?: string,
): void {
  if (!env.MCP_ANALYTICS) return;
  try {
    const write = Promise.resolve(
      env.MCP_ANALYTICS.writeDataPoint({
        indexes: [event],
        blobs: ["fideslayer-docs-mcp", status, documentSlug ?? ""],
        doubles: [durationMs, value],
      }),
    ).catch((error) => console.error("analytics write failed", error));
    waitUntil(write);
  } catch (error) {
    console.error("analytics write failed", error);
  }
}

function trackSearchResults(env: Env, waitUntil: WaitUntil, documents: Array<Pick<Document, "slug">>): void {
  documents.forEach((document, rank) => {
    track(env, waitUntil, "document:search_result", "returned", 0, rank + 1, document.slug);
  });
}

function indexRequest(url: string): Request {
  return new Request(url, { method: "GET" });
}

async function loadIndex(env: Env, waitUntil: WaitUntil): Promise<DocsIndex> {
  const url = env.DOCS_INDEX_URL ?? DEFAULT_INDEX_URL;
  const refreshInterval = refreshSeconds(env.DOCS_REFRESH_SECONDS);
  const cache = (caches as CacheStorage & { default: Cache }).default;
  const key = indexRequest(url);
  let cached: Response | undefined;
  let cachedIndex: DocsIndex | undefined;
  try {
    cached = await cache.match(key);
  } catch (error) {
    console.error("docs index cache lookup failed", error);
  }
  if (cached) {
    try {
      cachedIndex = validateIndex(await cached.clone().json());
    } catch (error) {
      console.error("docs index cached value is invalid", error);
    }
    const fetchedAt = Number(cached.headers.get("x-docs-fetched-at") ?? 0);
    const now = Date.now();
    if (cachedIndex && Number.isFinite(fetchedAt) && fetchedAt <= now && now - fetchedAt < refreshInterval * 1000) {
      track(env, waitUntil, "docs_index", "cache_hit");
      return cachedIndex;
    }
  }

  try {
    const response = await fetch(url, { cf: { cacheTtl: refreshInterval } });
    if (!response.ok) {
      throw new DocsIndexError("http_status", `docs index returned HTTP ${response.status}`);
    }
    const index = validateIndex(await response.json());
    const body = JSON.stringify(index);
    const cacheResponse = new Response(body, {
      headers: {
        "content-type": "application/json; charset=utf-8",
        "cache-control": `public, max-age=${refreshInterval}`,
        "x-docs-fetched-at": String(Date.now()),
      },
    });
    try {
      await cache.put(key, cacheResponse);
    } catch (error) {
      console.error("docs index cache write failed", error);
    }
    track(env, waitUntil, "docs_index", "refresh", 0, index.documents.length);
    return index;
  } catch (error) {
    if (cachedIndex) {
      track(env, waitUntil, "docs_index", "stale_cache");
      return cachedIndex;
    }
    track(env, waitUntil, "docs_index", "error");
    throw error;
  }
}

// Every tool only reads the docs index. Clients (for example human-approval policies) rely on this
// hint to tell reads from writes; without it, a docs lookup is treated like a mutation.
const READ_ONLY = { readOnlyHint: true } as const;

function createServer(env: Env, waitUntil: WaitUntil): McpServer {
  const server = new McpServer({ name: "fideslayer-docs-mcp", version: "0.1.0" });

  server.registerTool(
    "search_docs",
    {
      description: "Search FidesLayer documentation by terms.",
      annotations: READ_ONLY,
      inputSchema: {
        query: z.string().describe("Terms to search for in titles, descriptions, and Markdown content."),
        limit: z.number().int().min(1).max(20).optional().describe("Maximum number of matching documents."),
      },
    },
    async ({ query, limit = 10 }) => {
      const started = performance.now();
      try {
        const index = await loadIndex(env, waitUntil);
        const documents = searchDocuments(index.documents, query, limit);
        track(env, waitUntil, "tool:search_docs", "ok", performance.now() - started, documents.length);
        trackSearchResults(env, waitUntil, documents);
        return { content: [{ type: "text", text: JSON.stringify({ query, documents }) }] };
      } catch (error) {
        track(env, waitUntil, "tool:search_docs", "error", performance.now() - started);
        return { isError: true, content: [{ type: "text", text: String(error) }] };
      }
    },
  );

  server.registerTool(
    "fetch_doc",
    {
      description: "Fetch one FidesLayer documentation page by exact slug.",
      annotations: READ_ONLY,
      inputSchema: { slug: z.string().describe("Exact document slug, for example quickstart or mcp.") },
    },
    async ({ slug }) => {
      const started = performance.now();
      try {
        const document = (await loadIndex(env, waitUntil)).documents.find((item) => item.slug === slug);
        if (!document) {
          track(env, waitUntil, "tool:fetch_doc", "not_found", performance.now() - started);
          return { isError: true, content: [{ type: "text", text: `documentation slug not found: ${slug}` }] };
        }
        track(env, waitUntil, "tool:fetch_doc", "ok", performance.now() - started, 0, document.slug);
        return { content: [{ type: "text", text: JSON.stringify(document) }] };
      } catch (error) {
        track(env, waitUntil, "tool:fetch_doc", "error", performance.now() - started);
        return { isError: true, content: [{ type: "text", text: String(error) }] };
      }
    },
  );

  server.registerTool(
    "list_sections",
    {
      description: "List the available FidesLayer documentation pages.",
      annotations: READ_ONLY,
      inputSchema: {},
    },
    async () => {
      const started = performance.now();
      try {
        const documents = (await loadIndex(env, waitUntil)).documents.map(({ slug, title, url }) => ({ slug, title, url }));
        track(env, waitUntil, "tool:list_sections", "ok", performance.now() - started, documents.length);
        return { content: [{ type: "text", text: JSON.stringify({ documents }) }] };
      } catch (error) {
        track(env, waitUntil, "tool:list_sections", "error", performance.now() - started);
        return { isError: true, content: [{ type: "text", text: String(error) }] };
      }
    },
  );

  return server;
}

function jsonResponse(value: unknown, init?: ResponseInit): Response {
  return new Response(JSON.stringify(value), {
    ...init,
    headers: { "content-type": "application/json; charset=utf-8", ...(init?.headers ?? {}) },
  });
}

export default {
  async fetch(request: Request, env: Env, ctx: ExecutionContext): Promise<Response> {
    const waitUntil = ctx.waitUntil.bind(ctx);
    const { pathname } = new URL(request.url);
    if (pathname === "/health") {
      track(env, waitUntil, "http:health", "ok");
      return jsonResponse({ status: "ok", service: "fideslayer-docs-mcp", endpoint: "/mcp" });
    }
    if (pathname !== "/mcp" && !pathname.startsWith("/mcp/")) {
      track(env, waitUntil, "http:other", "not_found");
      return new Response("Not found", { status: 404 });
    }

    const started = performance.now();
    try {
      const transport = new WebStandardStreamableHTTPServerTransport({ sessionIdGenerator: undefined });
      await createServer(env, waitUntil).connect(transport);
      const response = await transport.handleRequest(request);
      track(env, waitUntil, "http:mcp", response.ok ? "ok" : "error", performance.now() - started, response.status);
      return response;
    } catch (error) {
      track(env, waitUntil, "http:mcp", "exception", performance.now() - started);
      throw error;
    }
  },
};
