# GraphQL and gRPC Conventions

Load this when the service uses GraphQL or gRPC instead of (or next to) REST.

## GraphQL

### Schema design

- Design the schema around the client's domain, not the database tables.
- Types are `PascalCase`, fields `camelCase`, enum values `SCREAMING_SNAKE_CASE`.
- Use `ID!` for identifiers and make them globally unique (`Invoice:inv_01H...`)
  if you support the Relay `node(id:)` pattern.
- Nullability: make fields non-null only when you can always produce them. A
  non-null field that errors nulls out its parent, which can blank a whole page.
- Mutations take one `input` argument and return a payload type:

```graphql
type Mutation {
  createInvoice(input: CreateInvoiceInput!): CreateInvoicePayload!
}
type CreateInvoicePayload {
  invoice: Invoice
  userErrors: [UserError!]!     # expected validation failures live here
}
type UserError { field: [String!], message: String!, code: String! }
```

Expected business errors go in `userErrors`; unexpected failures go in the
top-level `errors` array with an `extensions.code`.

### Pagination

Use Relay-style connections for lists: `invoices(first: Int, after: String):
InvoiceConnection!` with `edges { cursor node }` and `pageInfo { hasNextPage
endCursor }`. Cap `first` server-side.

### Performance and safety

- N+1 is the default failure mode. Batch per request with DataLoader (JS) or
  `strawberry.dataloader` / `aiodataloader` (Python). Create loaders per request
  so caches never leak between users.
- Limit query depth and complexity (`graphql-depth-limit`, `graphql-query-complexity`,
  Strawberry `QueryDepthLimiter`). Unbounded nested queries are a DoS vector.
- Consider persisted queries (allowlist of query hashes) for public clients.
- Disable introspection in production if the schema is not meant to be public.
- Authorize in resolvers or the data layer per object, not only on the top-level
  query. A nested `user { invoices }` path must check ownership too.

### Evolution

GraphQL is versionless: add fields freely, mark old ones `@deprecated(reason: "...")`,
watch field usage in your metrics, then remove when unused.

## gRPC

### Proto conventions (Google AIP style)

- Package with a version: `package billing.v1;`. Breaking changes go to `v2`.
- Services `PascalCase`, RPCs `VerbNoun` (`GetInvoice`, `ListInvoices`,
  `CreateInvoice`, `UpdateInvoice`, `DeleteInvoice`).
- One request and one response message per RPC (`GetInvoiceRequest`,
  `GetInvoiceResponse` or the resource itself). Never reuse request messages.
- Fields `snake_case`. Never reuse or renumber a field tag; `reserved` removed tags
  and names.
- List RPCs use `page_size`, `page_token`, `next_page_token`.
- Updates take a `google.protobuf.FieldMask update_mask`.

```proto
syntax = "proto3";
package billing.v1;

service InvoiceService {
  rpc GetInvoice(GetInvoiceRequest) returns (Invoice);
  rpc ListInvoices(ListInvoicesRequest) returns (ListInvoicesResponse);
}
message ListInvoicesRequest { int32 page_size = 1; string page_token = 2; string filter = 3; }
message ListInvoicesResponse { repeated Invoice invoices = 1; string next_page_token = 2; }
```

### Errors

Use canonical status codes (`INVALID_ARGUMENT`, `NOT_FOUND`, `PERMISSION_DENIED`,
`UNAUTHENTICATED`, `ALREADY_EXISTS`, `FAILED_PRECONDITION`, `RESOURCE_EXHAUSTED`,
`UNAVAILABLE`, `DEADLINE_EXCEEDED`) with `google.rpc.Status` details
(`BadRequest`, `ErrorInfo`) for machine-readable fields.

### Reliability

- Every client call sets a deadline. Propagate the remaining deadline downstream.
- Retry only `UNAVAILABLE` (and idempotent RPCs), with backoff, via the service config.
- Use `buf lint` and `buf breaking --against '.git#branch=main'` in CI.

### Verify

```bash
buf lint && buf breaking --against '.git#branch=main'
grpcurl -plaintext localhost:50051 list
grpcurl -plaintext -d '{"name":"invoices/inv_123"}' localhost:50051 billing.v1.InvoiceService/GetInvoice
```

## Sources

- GraphQL best practices: https://graphql.org/learn/best-practices/
- Relay cursor connections spec: https://relay.dev/graphql/connections.htm
- Google AIP (API Improvement Proposals): https://google.aip.dev/
- gRPC status codes: https://grpc.io/docs/guides/status-codes/
- Buf: https://buf.build/docs/
