# Choosing a contract-testing approach

| Situation | Approach |
|---|---|
| One repo, one team, backend and frontend deploy together | In-process API tests plus OpenAPI response validation. Pact is overhead. |
| Public API with many unknown clients | OpenAPI as the contract; Schemathesis and response validation in CI; versioning and deprecation policy |
| Several internal services owned by different teams, deployed independently | Pact consumer-driven contracts with a broker and `can-i-deploy` |
| Provider already has an OpenAPI spec, consumers use Pact | PactFlow bi-directional contracts (compare pacts with the spec) |
| Event-driven (Kafka, SQS) | Pact message pacts, or JSON Schema / Avro / Protobuf schema registry with compatibility checks |
| gRPC | Protobuf is the contract; `buf breaking` against the main branch catches incompatible changes |
| GraphQL | Schema checks (`graphql-inspector diff`), persisted operations validated against schema |

## Breaking-change rules of thumb (JSON over HTTP)

Safe for clients:
- Adding an optional request field.
- Adding a response field (if clients ignore unknown fields).
- Adding a new endpoint or a new enum value clients are told to tolerate.

Breaking:
- Removing or renaming a field, changing its type or nullability.
- Making an optional request field required.
- Changing status codes, error shapes, pagination or auth scheme.
- Tightening validation on existing inputs.

Detect automatically with `oasdiff breaking old.yaml new.yaml` in CI.

## Pact workflow summary

1. Consumer CI: run consumer tests, which write `pacts/*.json`; publish to the broker tagged with branch and version.
2. Provider CI: fetch pacts for the consumers' main and deployed versions; verify against the running provider with state handlers; publish results.
3. Before deploying either side: `pact-broker can-i-deploy --pacticipant web --version $SHA --to-environment production`.
4. After deploy: `pact-broker record-deployment`.
5. A webhook triggers provider verification when a consumer publishes a changed pact.
