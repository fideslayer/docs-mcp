import { McpServer } from "@modelcontextprotocol/sdk/server/mcp.js";
import { WebStandardStreamableHTTPServerTransport } from "@modelcontextprotocol/sdk/server/webStandardStreamableHttp.js";
import { z } from "zod";

interface Env {
  MCP_SESSIONS: DurableObjectNamespace;
  MCP_ANALYTICS?: AnalyticsEngineDataset;
  DOCS_INDEX_URL?: string;
  DOCS_REFRESH_SECONDS?: string;
}

interface Document {
  slug: string;
  title: string;
  description: string;
  audience?: string;
  url: string;
  markdown: string;
}

interface DocsIndex {
  schemaVersion: number;
  generatedAt: string;
  source: string;
  documents: Document[];
}

const DEFAULT_INDEX_URL = "https://docs.fideslayer.com/docs-index.json";
const DEFAULT_REFRESH_SECONDS = 300;
type WaitUntil = (promise: Promise<unknown>) => void;

function track(
  env: Env,
  waitUntil: WaitUntil,
  event: string,
  status: string,
  durationMs = 0,
  value = 0,
): void {
  if (!env.MCP_ANALYTICS) return;
  try {
    const write = Promise.resolve(
      env.MCP_ANALYTICS.writeDataPoint({
        indexes: [event, status],
        blobs: ["fideslayer-docs-mcp"],
        doubles: [durationMs, value],
      }),
    ).catch((error) => console.error("analytics write failed", error));
    waitUntil(write);
  } catch (error) {
    console.error("analytics write failed", error);
  }
}

function indexRequest(url: string): Request {
  return new Request(url, { method: "GET" });
}

function validateIndex(value: unknown): DocsIndex {
  if (!value || typeof value !== "object") {
    throw new Error("docs index is not an object");
  }
  const index = value as Partial<DocsIndex>;
  if (index.schemaVersion !== 1) {
    throw new Error(`unsupported docs index schema ${index.schemaVersion}`);
  }
  if (!Array.isArray(index.documents) || index.documents.some((document) => !document.slug)) {
    throw new Error("docs index contains an invalid document");
  }
  return index as DocsIndex;
}

async function loadIndex(env: Env, waitUntil: WaitUntil): Promise<DocsIndex> {
  const url = env.DOCS_INDEX_URL ?? DEFAULT_INDEX_URL;
  const refreshSeconds = Number(env.DOCS_REFRESH_SECONDS ?? DEFAULT_REFRESH_SECONDS);
  const cache = (caches as CacheStorage & { default: Cache }).default;
  const key = indexRequest(url);
  const cached = await cache.match(key);
  if (cached) {
    const fetchedAt = Number(cached.headers.get("x-docs-fetched-at") ?? 0);
    if (Date.now() - fetchedAt < refreshSeconds * 1000) {
      track(env, waitUntil, "docs_index", "cache_hit");
      return validateIndex(await cached.json());
    }
  }

  try {
    const response = await fetch(url, { cf: { cacheTtl: refreshSeconds } });
    if (!response.ok) {
      throw new Error(`docs index returned HTTP ${response.status}`);
    }
    const index = validateIndex(await response.json());
    const body = JSON.stringify(index);
    const cacheResponse = new Response(body, {
      headers: {
        "content-type": "application/json; charset=utf-8",
        "cache-control": `public, max-age=${refreshSeconds}`,
        "x-docs-fetched-at": String(Date.now()),
      },
    });
    await cache.put(key, cacheResponse);
    track(env, waitUntil, "docs_index", "refresh", 0, index.documents.length);
    return index;
  } catch (error) {
    if (cached) {
      track(env, waitUntil, "docs_index", "stale_cache");
      return validateIndex(await cached.json());
    }
    track(env, waitUntil, "docs_index", "error");
    throw error;
  }
}

function createServer(env: Env, waitUntil: WaitUntil): McpServer {
  const server = new McpServer({ name: "fideslayer-docs-mcp", version: "0.1.0" });

  server.registerTool(
    "search_docs",
    {
      description: "Search FidesLayer documentation by terms.",
      inputSchema: {
        query: z.string().describe("Terms to search for in titles, descriptions, and Markdown content."),
        limit: z.number().int().min(1).max(20).optional().describe("Maximum number of matching documents."),
      },
    },
    async ({ query, limit = 10 }) => {
      const started = performance.now();
      try {
        const index = await loadIndex(env, waitUntil);
        const terms = query.toLowerCase().split(/\s+/).filter(Boolean);
        const documents = terms.length === 0
          ? []
          : index.documents
              .filter((document) => {
                const haystack = `${document.title} ${document.description} ${document.markdown}`.toLowerCase();
                return terms.every((term) => haystack.includes(term));
              })
              .slice(0, limit)
              .map(({ slug, title, description, url }) => ({ slug, title, description, url }));
        track(env, waitUntil, "tool:search_docs", "ok", performance.now() - started, documents.length);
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
        track(env, waitUntil, "tool:fetch_doc", "ok", performance.now() - started);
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

export class McpSessionDurableObject {
  private readonly state: DurableObjectState;
  private readonly env: Env;
  private transport?: WebStandardStreamableHTTPServerTransport;

  constructor(state: DurableObjectState, env: Env) {
    this.state = state;
    this.env = env;
  }

  async fetch(request: Request): Promise<Response> {
    if (!this.transport) {
      const sessionId = request.headers.get("x-mcp-session-id");
      if (!sessionId) {
        return jsonResponse({ error: "missing internal MCP session id" }, { status: 400 });
      }
      this.transport = new WebStandardStreamableHTTPServerTransport({
        sessionIdGenerator: () => sessionId,
      });
      await createServer(this.env, this.state.waitUntil.bind(this.state)).connect(this.transport);
    }
    return this.transport.handleRequest(request);
  }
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
    const sessionId = request.headers.get("mcp-session-id") ?? crypto.randomUUID();
    const id = env.MCP_SESSIONS.idFromName(sessionId);
    const stub = env.MCP_SESSIONS.get(id);
    const headers = new Headers(request.headers);
    headers.set("x-mcp-session-id", sessionId);
    try {
      const response = await stub.fetch(new Request(request, { headers }));
      track(env, waitUntil, "http:mcp", response.ok ? "ok" : "error", performance.now() - started, response.status);
      return response;
    } catch (error) {
      track(env, waitUntil, "http:mcp", "exception", performance.now() - started);
      throw error;
    }
  },
};
