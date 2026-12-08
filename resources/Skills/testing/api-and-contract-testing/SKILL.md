---
name: api-and-contract-testing
description: "Use when testing an HTTP API or a client-service boundary. In-process API tests, OpenAPI schema checks, Schemathesis and Pact consumer contracts."
version: 1.0.0
author: Tensile
license: MIT
category: testing
metadata:
  tensile:
    tags: [testing, api, http, rest, openapi, contract-testing, pact, schemathesis, supertest, httpx]
    related_skills: [unit-and-integration-testing, property-based-and-fuzz-testing, performance-and-load-testing, testing-anti-patterns]
---

# API and Contract Testing

## Overview

APIs break in two ways: the server does the wrong thing, or the server and its
clients disagree about the shape of requests and responses. The first is caught
by API tests that call real endpoints. The second is caught by contract tests:
schema validation against an OpenAPI document, or consumer-driven contracts (Pact)
that each client publishes and the provider verifies.

**Core principle:** test the API through HTTP the way clients use it, and make
the agreement between client and server an executable artifact rather than a wiki page.

## When to Use

- Adding or changing an endpoint.
- A frontend or another service broke after a backend deploy.
- Mocks in client tests drifted from the real API.
- You have an OpenAPI spec and want to know whether the server honours it.

## Procedure

### 1. In-process API tests (fast, the bulk of the work)

Spin the app up in the test process, call it over HTTP semantics, use a real
test database (`unit-and-integration-testing`).

```ts
// Node: supertest with Express/Fastify/Koa
import request from 'supertest';
import { buildApp } from '../src/app';

const app = buildApp({ db: testDb });

it('creates an order and returns 201 with a Location header', async () => {
  const res = await request(app)
    .post('/api/orders')
    .set('Authorization', `Bearer ${testToken}`)
    .send({ sku: 'ABC-1234', qty: 2 })
    .expect('Content-Type', /json/)
    .expect(201);

  expect(res.headers.location).toMatch(/^\/api\/orders\/\d+$/);
  expect(res.body).toMatchObject({ sku: 'ABC-1234', qty: 2, status: 'pending' });
});

it('rejects qty 0 with a 422 problem response', async () => {
  const res = await request(app).post('/api/orders').set('Authorization', `Bearer ${testToken}`)
    .send({ sku: 'ABC-1234', qty: 0 });
  expect(res.status).toBe(422);
  expect(res.body.errors[0].field).toBe('qty');
});
```

```python
# Python: FastAPI/Starlette with httpx (Flask: app.test_client(), Django: APIClient)
import httpx, pytest
from app.main import app

@pytest.fixture
async def client():
    transport = httpx.ASGITransport(app=app)
    async with httpx.AsyncClient(transport=transport, base_url="http://test") as c:
        yield c

async def test_get_missing_order_is_404(client):
    r = await client.get("/api/orders/999999", headers=auth())
    assert r.status_code == 404
    assert r.json()["detail"] == "order not found"
```

```rust
// Rust/axum: drive the Router with tower::ServiceExt::oneshot
let res = app.oneshot(Request::post("/api/orders")
        .header("content-type", "application/json")
        .body(Body::from(r#"{"sku":"ABC-1234","qty":2}"#))?).await?;
assert_eq!(res.status(), StatusCode::CREATED);
```

### 2. Cover the matrix that actually breaks

For each endpoint, beyond the happy path:

- Auth: no token (401), wrong user or role (403), another tenant's resource (404 or 403, never 200).
- Validation: missing field, wrong type, boundary values, unknown fields.
- Not found, conflict (409 on duplicate), idempotency of PUT/DELETE and retried POSTs with idempotency keys.
- Pagination: first page, last page, empty, stable ordering.
- Error body shape is consistent (for example RFC 9457 problem details).
- Side effects: the row exists afterwards, the event was published, the email was queued.

### 3. Validate responses against the OpenAPI schema

If the project has an OpenAPI document, every API test can also assert the
response matches it.

```ts
// jest-openapi / chai-openapi-response-validator
import jestOpenAPI from 'jest-openapi';
jestOpenAPI(path.join(__dirname, '../openapi.yaml'));
expect(res).toSatisfyApiSpec();
```

```python
# openapi-core
from openapi_core import OpenAPI
spec = OpenAPI.from_file_path("openapi.yaml")
spec.validate_response(request_adapter, response_adapter)
```

### 4. Generate tests from the schema (Schemathesis)

Schemathesis reads the OpenAPI spec and sends property-based requests, reporting
500s, schema violations and spec mismatches. Point it only at a local or staging
server you own.

```bash
pip install schemathesis
st run http://localhost:8000/openapi.json --checks all --max-examples 50
```

```python
import schemathesis
schema = schemathesis.openapi.from_asgi("/openapi.json", app)

@schema.parametrize()
def test_api_conforms(case):
    case.call_and_validate()
```

### 5. Consumer-driven contracts with Pact

Use when separate teams or repos own the client and the provider. The consumer
test runs against a Pact mock server and records the interactions it relies
on; the provider replays them against the real service.

```ts
// consumer (web app) - @pact-foundation/pact v13+
import { PactV4, MatchersV3 as M } from '@pact-foundation/pact';

const provider = new PactV4({ consumer: 'web', provider: 'orders-api' });

it('fetches an order', () =>
  provider.addInteraction()
    .given('order 42 exists')
    .uponReceiving('a request for order 42')
    .withRequest('GET', '/api/orders/42')
    .willRespondWith(200, b => b.jsonBody({ id: M.integer(42), status: M.regex('pending|paid', 'pending') }))
    .executeTest(async server => {
      const order = await new OrdersClient(server.url).get(42);
      expect(order.status).toBe('pending');
    }));
```

```ts
// provider (orders-api)
import { Verifier } from '@pact-foundation/pact';
await new Verifier({
  providerBaseUrl: 'http://localhost:8080',
  pactBrokerUrl: process.env.PACT_BROKER_URL,
  provider: 'orders-api',
  stateHandlers: { 'order 42 exists': () => seedOrder({ id: 42, status: 'pending' }) },
  publishVerificationResult: !!process.env.CI,
}).verifyProvider();
```

Pact rules: use matchers (types and regexes), not exact values; the consumer
specifies only fields it actually reads; provider states seed data; run
`can-i-deploy` before releasing either side. Python: `pact-python`;
Rust: `pact_consumer`. See `references/contract-testing-choices.md`.

### 6. Keep client mocks honest

If client tests use MSW or respx, generate handlers or fixtures from the OpenAPI
spec, or from recorded Pact interactions, so they cannot drift silently.

## Pitfalls

| Mistake | Fix |
|---|---|
| Only checking status codes | Assert body, headers and the side effect |
| Testing against a shared staging DB | Per-test data, real DB in a container |
| Pact contracts with exact values everywhere | Matchers; specify only what the consumer reads |
| Contract tests used as functional tests of the provider | Contracts check shape and agreement; behaviour belongs in provider API tests |
| OpenAPI spec written once and never checked | Validate responses in tests or run Schemathesis in CI |
| Tenant isolation not tested | Explicit test: user A requests user B's resource |
| Running Schemathesis or load against production | Local or staging you own only |

## Verification checklist

- [ ] API tests run through HTTP semantics against a real test database; output quoted.
- [ ] Bug fixes: a failing request test reproduced the bug before the fix.
- [ ] Auth, validation, not-found and tenant-isolation cases exist for changed endpoints.
- [ ] Responses validated against the OpenAPI spec when one exists.
- [ ] For Pact: consumer test generates the pact, provider verification run and passing (output shown).
- [ ] No test hits third-party or production endpoints.

## Sources

- supertest: https://github.com/ladjs/supertest; HTTPX transports: https://www.python-httpx.org/advanced/transports/
- Schemathesis: https://schemathesis.readthedocs.io
- Pact docs: https://docs.pact.io (consumer tests, provider verification, can-i-deploy)
- OpenAPI: https://spec.openapis.org; RFC 9457 problem details: https://www.rfc-editor.org/rfc/rfc9457
