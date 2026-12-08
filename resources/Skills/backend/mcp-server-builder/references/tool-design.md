# MCP Tool Design, Transports and Testing

Reference for `mcp-server-builder`.

## Naming

- `service_verb_noun`, snake_case: `crm_find_contact`, `crm_create_note`,
  `crm_list_deals`. The prefix avoids collisions when a client loads many servers.
- Verbs from a small fixed set: `get`, `list`, `search`, `create`, `update`,
  `delete`, plus domain verbs (`refund`, `send`, `deploy`).
- One tool per user intent. Merge endpoints the agent always calls together
  (e.g. `crm_get_contact` returns the contact plus its last 5 activities).

## Descriptions

The description is the agent's entire manual. Include:

1. What it does and what it returns (one or two sentences).
2. When to use it instead of a sibling tool.
3. Required preconditions ("needs a contact_id from crm_find_contact").
4. Side effects and whether it is reversible.

Parameter descriptions carry the format and an example: `"ISO 8601 date, e.g.
2026-03-01"`. Prefer enums over free strings. Defaults should be the safe and
common choice.

## Output

- Return what the agent needs to take the next step: IDs, names, statuses, URLs,
  short summaries. Drop internal fields, HTML, base64 blobs.
- Offer `response_format: "markdown" | "json"` only if both are genuinely useful;
  otherwise return compact JSON text plus `structuredContent` (with an
  `outputSchema` when the shape is stable).
- Truncate long results deterministically and say so: `"truncated": true,
  "hint": "narrow the query or pass cursor"`.
- Paginate with `limit` (capped) and an opaque `cursor`; return `next_cursor`
  or `null`.
- Use human-readable timestamps and units alongside raw values when helpful.

## Errors

| Situation | Return |
|---|---|
| Invalid arguments the schema could not catch | `isError: true`, say which argument and a valid example |
| Not found | `isError: true`, suggest the lookup tool to call |
| Upstream 401/403 | `isError: true`, "The server's credentials lack permission X"; never print the credential |
| Upstream 429 | `isError: true`, include the wait time from `Retry-After` |
| Timeout | `isError: true`, suggest a narrower query or retry |
| Malformed JSON-RPC / unknown tool | Protocol error (the SDK handles this) |

In the TypeScript SDK, an exception thrown inside a tool handler is turned into
an `isError: true` result with the error message, so throw errors whose
`message` is written for the model. Never include stack traces or upstream
response bodies that may contain secrets.

## Annotations

| Hint | True when |
|---|---|
| `readOnlyHint` | The tool changes nothing |
| `destructiveHint` | It can delete or overwrite (only meaningful when not read-only) |
| `idempotentHint` | Repeating the same call has no further effect |
| `openWorldHint` | It talks to external systems or the internet |

Hints are advisory for clients; they never replace server-side authorization.

## Streamable HTTP (TypeScript SDK v2)

Install `@modelcontextprotocol/express @modelcontextprotocol/node express`.
Create a fresh `McpServer` per request through a factory (do not share one
instance across HTTP requests), and wrap it in the SDK's handler:

```ts
import { createMcpExpressApp } from "@modelcontextprotocol/express";
import { toNodeHandler } from "@modelcontextprotocol/node";
import { createMcpHandler, McpServer } from "@modelcontextprotocol/server";

function createServer(): McpServer {
  const server = new McpServer({ name: "billing-mcp-server", version: "1.0.0" });
  registerBillingTools(server);          // the same registerTool calls as the stdio version
  return server;
}

const app = createMcpExpressApp();       // JSON body parsing + Host/Origin checks for localhost
const handle = toNodeHandler(createMcpHandler(createServer));
app.all("/mcp", (req, res) => void handle(req, res, req.body));
app.listen(Number(process.env.PORT ?? 3000), "127.0.0.1");
```

For remote deployment put authentication in front of `/mcp` (validate an OAuth
access token issued for this server's audience, per the MCP authorization spec),
bind to the right interface, and rate limit. Check the SDK README for the
current helper names; they changed between v1 and v2.

v1 (`@modelcontextprotocol/sdk`) uses `StreamableHTTPServerTransport` from
`@modelcontextprotocol/sdk/server/streamableHttp.js` created per request.

## Streamable HTTP (Python)

```python
mcp = FastMCP("billing-mcp-server", stateless_http=True, json_response=True)
mcp.run(transport="streamable-http")      # serves /mcp on port 8000 by default
```

Or mount it into an existing ASGI app (FastAPI/Starlette) via
`mcp.streamable_http_app()`, keeping your existing auth middleware in front.

## Client configuration example

```json
{
  "mcpServers": {
    "billing": {
      "command": "node",
      "args": ["/absolute/path/to/billing-mcp-server/dist/index.js"],
      "env": { "BILLING_API_KEY": "set-in-the-client-not-in-the-repo" }
    }
  }
}
```

Use absolute paths; clients start servers from an unpredictable working directory.

## Testing ladder

1. **Unit**: call handler functions directly with a mocked API client.
2. **Protocol smoke**: `python3 scripts/mcp_stdio_smoke.py -- <server command>`
   performs `initialize`, `notifications/initialized`, `tools/list`, and
   optionally one `tools/call`, failing if anything non-JSON hits stdout.
3. **Inspector**: `npx @modelcontextprotocol/inspector <command> <args>` (UI) or
   `--cli ... --method tools/list` for scripted checks.
4. **Agent evaluation**: 5–10 realistic, read-only questions with verifiable
   answers ("Which customer has the largest unpaid invoice?"). Run them through
   a real client, note where the agent picked the wrong tool or misread output,
   and fix names, descriptions, or output shape.
