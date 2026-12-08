---
name: api-design
description: "Use when designing or changing an HTTP, GraphQL or gRPC API. Contract first: resources, errors, pagination, idempotency, versioning, then curl proof."
version: 1.0.0
author: Tensile (adapted from wshobson/agents api-design-principles)
license: MIT
category: backend
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: backend
    tags: [backend, api, rest, graphql, grpc, openapi, pagination, idempotency, versioning, rfc9457]
    related_skills: [auth-implementation, database-schema-and-migrations, observability-and-reliability, attacker-mindset-web-security, test-driven-development]
---

# API Design

An API is a contract other people build on. Changing it later costs far more
than getting it right now. Design the contract first, write it down as OpenAPI
(or a `.proto` / GraphQL schema), then implement against it and prove it with
real requests.

## When to Use

- Adding or changing endpoints, request/response shapes, or status codes
- Choosing between REST, GraphQL and gRPC for a new service
- Adding pagination, filtering, bulk operations, webhooks or file uploads
- Reviewing an API PR, or fixing inconsistent errors across endpoints

## The Rules

```
1. CONTRACT FIRST: write or update the OpenAPI / proto / SDL before the handler.
2. NEVER BREAK CLIENTS: additive changes only inside a version.
3. ONE ERROR FORMAT: application/problem+json (RFC 9457) everywhere.
4. AUTHORIZE EVERY REQUEST on the server, per object, not just per route.
5. PROVE IT: show real curl output or test runs, never invented responses.
```

## Choose the Style

| Need | Pick | Why |
|---|---|---|
| Public API, broad clients, cacheable reads | REST + OpenAPI | Works with curl, HTTP caches, every language |
| Many client shapes over one graph (mobile + web), aggregating backends | GraphQL | Client selects fields; one round trip |
| Internal service-to-service, streaming, strict schemas, low latency | gRPC + protobuf | Codegen, HTTP/2, deadlines built in |
| Browser-to-own-backend in a TS monorepo | tRPC or typed route handlers | End-to-end types, no public contract |
| Server pushes events to third parties | Webhooks (signed) | Pull-free integration |

Do not mix styles inside one public surface without a reason. Details on
GraphQL and gRPC conventions: `references/graphql-and-grpc.md`.

## Procedure

### 1. Model resources, not actions

- Nouns, plural, lowercase, kebab-case: `/v1/invoices`, `/v1/invoices/{id}/line-items`.
- Nest at most one level; beyond that use filters: `/v1/line-items?invoice_id=...`.
- Actions that do not map to CRUD become sub-resources or custom methods:
  `POST /v1/invoices/{id}:send` (Google style) or `POST /v1/invoices/{id}/send`.
- IDs are opaque strings (UUIDv7, ULID, or prefixed like `inv_01H...`). Never
  expose sequential integers for objects users should not enumerate.
- Pick one casing for JSON fields (snake_case or camelCase) and keep it everywhere.
- Timestamps are RFC 3339 in UTC: `"2026-01-31T12:00:00Z"`. Money is an integer
  minor unit plus currency: `{"amount": 1999, "currency": "EUR"}`.

### 2. Methods and status codes

| Method | Use | Idempotent | Success |
|---|---|---|---|
| GET | Read | yes | 200 (304 with ETag) |
| POST | Create / non-idempotent action | no (make it so with Idempotency-Key) | 201 + `Location`, or 202 for async |
| PUT | Full replace | yes | 200 / 204 |
| PATCH | Partial update (JSON Merge Patch RFC 7396) | should be | 200 |
| DELETE | Remove | yes | 204 (also 204 or 404 if already gone, decide once) |

| Code | Meaning |
|---|---|
| 400 | Malformed request (bad JSON, wrong type) |
| 401 | Not authenticated (missing/invalid credentials) |
| 403 | Authenticated, not allowed |
| 404 | Not found, or exists but caller may not know (prefer this over 403 for other tenants' objects) |
| 409 | Conflict (duplicate, version mismatch) |
| 412 | `If-Match` precondition failed |
| 422 | Well-formed but fails validation |
| 429 | Rate limited, include `Retry-After` |
| 500/503 | Server fault / temporarily unavailable |

### 3. Errors: RFC 9457 problem details

Every error, from every endpoint and middleware, has the same shape and
`Content-Type: application/problem+json`:

```json
{
  "type": "https://api.example.com/problems/validation-error",
  "title": "Request validation failed",
  "status": 422,
  "detail": "2 fields are invalid",
  "instance": "/v1/invoices",
  "errors": [{ "pointer": "/amount", "detail": "must be > 0" }],
  "trace_id": "4bf92f3577b34da6a3ce929d0e0e4736"
}
```

Never put stack traces, SQL, or internal hostnames in `detail`. Log them with the
`trace_id` instead.

### 4. Pagination, filtering, sorting

| Approach | Use when | Avoid when |
|---|---|---|
| Cursor (keyset) `?limit=50&cursor=...` | Default for anything that grows; stable under inserts | Users need "jump to page 37" |
| Offset `?limit=50&offset=100` | Small admin tables, need page numbers | Large tables (`OFFSET` scans and discards rows) |

Cursor = opaque base64 of the last row's sort key and id. Return
`{"data": [...], "next_cursor": "..." | null}`. Cap `limit` server-side (e.g.
max 100). Filters are explicit query params (`?status=paid&created_after=...`);
sorting is an allowlist (`?sort=-created_at`), never a raw column name passed
into SQL.

### 5. Idempotency for unsafe retries

Clients and proxies retry. A retried `POST /payments` must not charge twice.
Accept an `Idempotency-Key` header on non-idempotent POSTs:

```ts
// Hono/Express-style sketch: store key -> response for 24h, scoped to the caller
const key = c.req.header("Idempotency-Key");
if (key) {
  const prior = await db.idempotency.find({ userId, key });
  if (prior) {
    if (prior.requestHash !== hash(body)) return problem(c, 422, "Idempotency-Key reused with a different body");
    return c.json(prior.response, prior.status); // replay, do not re-execute
  }
}
const result = await createPayment(userId, body);           // inside one transaction with the insert below
await db.idempotency.insert({ userId, key, requestHash: hash(body), status: 201, response: result });
```

Use a unique constraint on `(user_id, key)` so concurrent duplicates fail fast
(return 409 while the first is in flight).

### 6. Versioning and evolution

- Version in the path for public APIs (`/v1`), or a dated header
  (`Api-Version: 2026-01-01`) if you need fine-grained evolution.
- Additive and safe: new optional fields, new endpoints, new enum values (only if
  clients were told to tolerate unknown values).
- Breaking: removing/renaming fields, changing types or meaning, tightening
  validation, changing defaults. These need a new version plus a deprecation
  window announced with `Deprecation` and `Sunset` headers.
- Clients must ignore unknown fields; servers must not require new fields.

### 7. Concurrency and caching

- `ETag` on reads; `If-None-Match` gives 304. `If-Match` on updates gives
  optimistic locking (412 on mismatch).
- `Cache-Control: private, no-store` on anything user-specific. Public caching
  only for genuinely public data.

### 8. Write the contract, then implement

```yaml
# openapi.yaml (fragment)
paths:
  /v1/invoices/{id}:
    get:
      operationId: getInvoice
      security: [{ bearerAuth: [] }]
      parameters: [{ name: id, in: path, required: true, schema: { type: string } }]
      responses:
        "200": { content: { application/json: { schema: { $ref: "#/components/schemas/Invoice" } } } }
        "404": { content: { application/problem+json: { schema: { $ref: "#/components/schemas/Problem" } } } }
```

Validate input at the edge with a schema (Zod/Valibot in TS, Pydantic in
FastAPI, DRF serializers in Django), reject unknown fields on writes to stop
mass assignment, and generate types or clients from the contract.

```python
# FastAPI: schema validation + per-object authorization + problem details
class InvoiceCreate(BaseModel):
    model_config = ConfigDict(extra="forbid")      # unknown fields -> 422
    amount: conint(gt=0)
    currency: constr(pattern=r"^[A-Z]{3}$")

@app.get("/v1/invoices/{invoice_id}")
async def get_invoice(invoice_id: str, user: User = Depends(current_user), db=Depends(get_db)):
    inv = await db.fetch_one(
        "SELECT * FROM invoices WHERE id = :id AND tenant_id = :t",   # parameterised, tenant-scoped
        {"id": invoice_id, "t": user.tenant_id})
    if inv is None:
        raise ProblemError(404, "Invoice not found")
    return inv
```

## Security Baseline

- Authenticate and authorize on the server on every request; check object
  ownership/tenant in the query itself, not only in middleware.
- Parameterised queries only. Sort/filter fields go through an allowlist.
- Secrets stay on the server; never return tokens, hashes or internal fields
  (serialize with an explicit output schema).
- Validate size limits: body size, `limit` caps, string lengths, array lengths.
- Rate limit auth and expensive endpoints. Sign outgoing webhooks (HMAC with
  timestamp) and verify incoming ones.
- For a full review load `attacker-mindset-web-security`; for AI-generated
  codebases also `vibe-coded-app-audit`.

## Pitfalls

- 200 with `{"error": ...}` in the body. Use real status codes.
- Different error shapes from the framework's 404/422 handler and your own code.
  Override the default handlers.
- Leaking existence: 403 for another tenant's object tells the caller it exists.
- Unbounded list endpoints. Every list is paginated from day one.
- Booleans that later need a third state. Prefer enums (`status`) for lifecycle.
- Returning ORM objects directly, which leaks columns added later.

## Verification Checklist

Run these against the local server and paste the real output in your report:

```bash
npx @redocly/cli lint openapi.yaml                       # or: npx @stoplight/spectral-cli lint openapi.yaml
curl -si localhost:3000/v1/invoices?limit=2 -H "Authorization: Bearer $TOKEN_A"   # 200 + next_cursor
curl -si localhost:3000/v1/invoices/$INVOICE_OF_A -H "Authorization: Bearer $TOKEN_B"   # 404 problem+json
curl -si -X POST localhost:3000/v1/invoices -H "Authorization: Bearer $TOKEN_A" \
  -H 'Content-Type: application/json' -d '{"amount":-1,"currency":"eur","role":"admin"}'   # 422, lists all 3 problems
K=$(uuidgen); for i in 1 2; do curl -s -X POST localhost:3000/v1/payments -H "Idempotency-Key: $K" \
  -H "Authorization: Bearer $TOKEN_A" -H 'Content-Type: application/json' -d '{"amount":100}'; echo; done   # same id twice
curl -si localhost:3000/v1/invoices                      # 401 problem+json
```

- [ ] Contract lints clean and matches the implementation (contract tests, e.g. Schemathesis: `schemathesis run openapi.yaml --url http://localhost:3000`)
- [ ] Every error path returns `application/problem+json`
- [ ] Cross-tenant read returns 404, covered by an automated test
- [ ] Lists are paginated with a server-side cap
- [ ] Idempotent replay returns the same resource, no duplicate row in the DB
- [ ] No breaking change inside the current version (diff the spec: `npx oasdiff breaking old.yaml openapi.yaml`)

## Sources

- RFC 9457 Problem Details: https://www.rfc-editor.org/rfc/rfc9457
- Google API Design Guide: https://cloud.google.com/apis/design
- Zalando RESTful API Guidelines: https://opensource.zalando.com/restful-api-guidelines/
- IETF Idempotency-Key header draft: https://datatracker.ietf.org/doc/draft-ietf-httpapi-idempotency-key-header/
- OpenAPI Specification: https://spec.openapis.org/oas/latest.html
- Structure informed by wshobson/agents `api-design-principles`
  (https://github.com/wshobson/agents/tree/main/plugins/backend-development/skills/api-design-principles),
  MIT License, Copyright (c) 2024 Seth Hobson.
