---
name: mcp-server-builder
description: "Use when building or reviewing an MCP server for an API or tool. Official TS/Python SDKs, agent-friendly tools, safe auth, tested with MCP Inspector."
version: 1.0.0
author: Tensile
license: MIT
category: backend
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: backend
    tags: [backend, mcp, model-context-protocol, agents, tools, typescript, python, fastmcp, inspector, llm]
    related_skills: [api-design, auth-implementation, observability-and-reliability, attacker-mindset-web-security, test-driven-development]
---

# MCP Server Builder

An MCP (Model Context Protocol) server exposes tools, resources and prompts to
AI agents over a standard JSON-RPC protocol. Its users are models: they choose
tools from names and descriptions, read every byte you return, and recover from
errors only if the message tells them how. Build for that reader.

## When to Use

- Wrapping an internal or third-party API so agents can use it
- Exposing a database, file store, or internal system to coding agents
- Reviewing an existing MCP server for usability, safety, or protocol errors
- Moving a local stdio server to a remote Streamable HTTP server

## The Rules

```
1. USE THE OFFICIAL SDK (TypeScript or Python). Never hand-roll the protocol.
2. FEW, WELL-NAMED, WORKFLOW-SHAPED TOOLS with strict input schemas.
3. TOOL OUTPUT IS UNTRUSTED INPUT TO A MODEL. Bound it, and never echo secrets.
4. ACT ONLY WITH THE CALLER'S PERMISSIONS. Authorize every tool call server-side.
5. STDOUT IS THE PROTOCOL on stdio servers: logs go to stderr.
6. PROVE IT with MCP Inspector or a scripted client, not by reading the code.
```

## Decision Table

| Question | Choose |
|---|---|
| Language | TypeScript (broadest client support, Zod schemas) or Python (Pydantic, fast to write). Match the team's stack |
| Runs on the user's machine, launched by the client | stdio transport |
| Shared/remote server, multiple users | Streamable HTTP (stateless JSON responses unless you need server-initiated streams) |
| Remote server needs user identity | OAuth 2.1 per the MCP authorization spec (server is a resource server; validate tokens) |
| Read-only data the client should load into context | Resource (`uri` addressable) |
| An action or a query with parameters | Tool |
| A reusable instruction template | Prompt |

SDK versions: the TypeScript SDK v2 ships as `@modelcontextprotocol/server`;
v1 (`@modelcontextprotocol/sdk`) is maintenance-only. In Python, `pip install
"mcp[cli]"`; released 1.x uses `from mcp.server.fastmcp import FastMCP`, newer
releases expose `from mcp.server import MCPServer`. **Check what is installed
(`npm ls`, `pip show mcp`) and follow that version's README** rather than
mixing examples across versions.

## Procedure

### 1. Plan the tool surface

- List the 5–15 tasks an agent will actually do ("find a customer by email",
  "refund an order"), not every API endpoint.
- Name tools `service_verb_noun` in snake_case (`billing_list_invoices`,
  `billing_refund_order`) so they do not collide with other servers' tools.
- For each tool write: one-sentence purpose, when to use it vs similar tools,
  parameters with constraints and examples, what it returns, and side effects.
- Mark behaviour with annotations: `readOnlyHint`, `destructiveHint`,
  `idempotentHint`, `openWorldHint`. Clients use them to decide on confirmation.

More guidance on naming, descriptions, pagination and error text:
`references/tool-design.md`.

### 2. Scaffold (TypeScript, SDK v2)

```bash
npm init -y && npm pkg set type=module
npm i @modelcontextprotocol/server zod
npm i -D typescript tsx @types/node
```

```ts
// src/index.ts
import { McpServer } from "@modelcontextprotocol/server";
import { StdioServerTransport } from "@modelcontextprotocol/server/stdio";
import * as z from "zod/v4";

const API_KEY = process.env.BILLING_API_KEY;            // from env, never a tool argument
if (!API_KEY) { console.error("BILLING_API_KEY is required"); process.exit(1); }

const server = new McpServer({ name: "billing-mcp-server", version: "1.0.0" });

server.registerTool(
  "billing_list_invoices",
  {
    title: "List invoices",
    description: "List a customer's invoices, newest first. Use billing_find_customer first to get customer_id.",
    inputSchema: z.strictObject({
      customer_id: z.string().regex(/^cus_[A-Za-z0-9]+$/).describe("Customer ID, e.g. cus_123"),
      status: z.enum(["draft", "open", "paid", "void"]).optional(),
      limit: z.number().int().min(1).max(50).default(20),
      cursor: z.string().optional().describe("next_cursor from a previous call"),
    }),
    annotations: { readOnlyHint: true, openWorldHint: true },
  },
  async ({ customer_id, status, limit, cursor }) => {
    const page = await listInvoices({ customer_id, status, limit, cursor });   // fetch with timeout
    const result = { count: page.items.length, invoices: page.items.map(summarise), next_cursor: page.next ?? null };
    return { content: [{ type: "text", text: JSON.stringify(result, null, 2) }], structuredContent: result };
  },
);

await server.connect(new StdioServerTransport());
console.error("billing-mcp-server running on stdio");    // stderr, not stdout
```

For v1 projects the imports are `@modelcontextprotocol/sdk/server/mcp.js` and
`@modelcontextprotocol/sdk/server/stdio.js`, and `inputSchema` is a plain object
of Zod fields. Streamable HTTP setup: `references/tool-design.md`.

### 3. Scaffold (Python)

```python
# server.py  (mcp 1.x; on newer releases: from mcp.server import MCPServer)
import os
from typing import Annotated, Literal
from pydantic import Field
from mcp.server.fastmcp import FastMCP
from mcp.types import ToolAnnotations

mcp = FastMCP("billing-mcp-server")
API_KEY = os.environ["BILLING_API_KEY"]

@mcp.tool(annotations=ToolAnnotations(readOnlyHint=True, openWorldHint=True))
async def billing_list_invoices(
    customer_id: Annotated[str, Field(pattern=r"^cus_[A-Za-z0-9]+$", description="Customer ID, e.g. cus_123")],
    status: Literal["draft", "open", "paid", "void"] | None = None,
    limit: Annotated[int, Field(ge=1, le=50)] = 20,
    cursor: str | None = None,
) -> dict:
    """List a customer's invoices, newest first. Use billing_find_customer first to get customer_id."""
    page = await list_invoices(customer_id, status, limit, cursor)    # httpx with timeout
    return {"count": len(page.items), "invoices": [summarise(i) for i in page.items], "next_cursor": page.next}

if __name__ == "__main__":
    mcp.run()        # stdio by default; mcp.run(transport="streamable-http") for HTTP
```

Never `print()` to stdout in a stdio server; use `logging` to stderr or the
context's logging methods.

### 4. Implement each tool well

- Validate input with the schema; reject unknown keys (`strictObject`, Pydantic
  `extra="forbid"`).
- Every upstream call has a timeout and honours cancellation.
- Return concise, high-signal data: summaries and IDs, not raw 200-field API
  objects. Cap response size (for example 25k characters) and paginate with a
  `cursor`/`next_cursor`.
- Errors are returned as tool results with `isError: true` and a message that
  says what to do next ("Customer not found. Call billing_find_customer with an
  email to get a valid customer_id."). Protocol errors are for malformed requests only.
- Destructive tools require explicit parameters (no "delete all" defaults),
  support dry runs where possible, and are idempotent where the API allows.

### 5. Test and evaluate

- Unit test the handlers as plain functions with the upstream API mocked.
- Run the server in MCP Inspector and call every tool, including failure cases.
- Script a smoke test (`scripts/mcp_stdio_smoke.py`) for CI.
- Write 5–10 realistic evaluation questions an agent should be able to answer
  using only your tools, run them with a real client, and fix the tool names,
  descriptions or outputs that made the agent stumble.

## Security Baseline

- Credentials come from server-side env or the OAuth flow, never from tool
  arguments, and never appear in tool output, errors or logs.
- Authorize every tool call on the server for the authenticated user/tenant;
  the model is not a security boundary and can be steered by prompt injection
  in data it reads. Do not pass the client's token through to upstream APIs
  (token passthrough is forbidden by the MCP spec); exchange or use your own credentials.
- Parameterised queries for database tools; no "run arbitrary SQL" tool against
  production. Read-only DB roles for read tools.
- File tools: resolve paths and confine them to an allowlisted root (no `..`,
  no symlink escape). URL-fetching tools: block internal addresses (SSRF).
- Remote HTTP servers: validate the `Origin` header, bind to localhost for local
  use, require auth, rate limit.
- Treat text returned from upstream as untrusted; do not let it trigger other
  destructive tools without user confirmation.
- Review with `attacker-mindset-web-security`; for AI-generated servers also
  `vibe-coded-app-audit`.

## Pitfalls

- Logging to stdout in a stdio server: corrupts the JSON-RPC stream, the client
  shows "connection closed".
- One tool per REST endpoint (80 tools): agents pick the wrong one. Consolidate.
- Vague descriptions ("Gets data"). The description is the agent's only manual.
- Returning huge JSON blobs that blow the agent's context.
- Throwing exceptions with stack traces instead of actionable `isError` results.
- Mixing SDK v1 and v2 imports, or FastMCP examples from a different major version.
- Relative paths in the client config: clients launch servers from an unknown cwd.

## Verification Checklist

Include the real output of each:

```bash
npx tsc --noEmit                                                     # TS: type-checks
npx @modelcontextprotocol/inspector --cli node dist/index.js --method tools/list
npx @modelcontextprotocol/inspector --cli node dist/index.js --method tools/call \
  --tool-name billing_list_invoices --tool-arg customer_id=cus_123
uv run mcp dev server.py                                             # Python: opens Inspector UI
python3 scripts/mcp_stdio_smoke.py -- node dist/index.js             # stdlib smoke test, any language
```

- [ ] `initialize` and `tools/list` succeed; every tool has a description and input schema
- [ ] Each tool called once with valid input and once with invalid input; invalid input returns an actionable error
- [ ] Nothing but JSON-RPC appears on stdout (smoke script fails otherwise)
- [ ] No secret appears in any tool result or log line
- [ ] Destructive tools carry `destructiveHint: true` and were tested against a sandbox, not production
- [ ] Evaluation questions answered correctly by a real agent using only the server

## Sources

- Model Context Protocol specification: https://modelcontextprotocol.io/specification
- MCP security best practices: https://modelcontextprotocol.io/specification/draft/basic/security_best_practices
- MCP TypeScript SDK: https://github.com/modelcontextprotocol/typescript-sdk
- MCP Python SDK: https://github.com/modelcontextprotocol/python-sdk
- MCP Inspector: https://github.com/modelcontextprotocol/inspector
- Workflow informed by anthropics/skills `mcp-builder` (Apache-2.0,
  https://github.com/anthropics/skills/tree/main/skills/mcp-builder); prose and
  code here are original.
