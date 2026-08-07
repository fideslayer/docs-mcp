import { Container, getContainer } from "@cloudflare/containers";

interface Env {
  DOCS_MCP: DurableObjectNamespace<DocsMcpContainer>;
}

export class DocsMcpContainer extends Container {
  defaultPort = 8090;
  sleepAfter = "10m";
  envVars = {
    DOCS_MCP_BIND: "0.0.0.0:8090",
    DOCS_INDEX_URL: "https://docs.fideslayer.com/docs-index.json",
    DOCS_REFRESH_SECONDS: "300",
  };
}

export default {
  async fetch(request: Request, env: Env): Promise<Response> {
    const { pathname } = new URL(request.url);
    if (pathname === "/health" || pathname === "/mcp" || pathname.startsWith("/mcp/")) {
      return getContainer(env.DOCS_MCP, "docs-mcp").fetch(request);
    }
    return new Response("Not found", { status: 404 });
  },
};
