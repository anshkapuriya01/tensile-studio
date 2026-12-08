---
name: backend-architecture-patterns
description: "Use when structuring a backend or splitting a service. Modular monolith first, ports and adapters, outbox events; microservices and CQRS only on evidence."
version: 1.0.0
author: Tensile (adapted from wshobson/agents architecture-patterns and microservices-patterns)
license: MIT
category: backend
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: backend
    tags: [backend, architecture, hexagonal, clean-architecture, ddd, modular-monolith, microservices, outbox, cqrs, saga, events]
    related_skills: [api-design, database-schema-and-migrations, caching-and-queues, observability-and-reliability, test-driven-development]
---

# Backend Architecture Patterns

Architecture is the set of decisions that are expensive to change. Make few of
them, make them late, and keep business rules independent of frameworks and
infrastructure so the cheap decisions stay cheap.

## When to Use

- Starting a new backend or adding a large feature area
- A codebase where business logic lives in route handlers or ORM models and is hard to test
- Someone proposes microservices, event sourcing, CQRS, or a message bus
- Two modules keep breaking each other, or deploys block across teams

## The Rules

```
1. START WITH A MODULAR MONOLITH. Split a service out only for a measured reason.
2. DEPENDENCIES POINT INWARD: domain code imports no framework, ORM or HTTP client.
3. ONE OWNER PER TABLE. Modules talk through interfaces or events, never each other's tables.
4. NO DUAL WRITES: publishing an event and committing data must be atomic (outbox).
5. WRITE THE DECISION DOWN (short ADR) with the evidence that justified it.
```

## Decision Table: How Much Architecture

| Situation | Choose |
|---|---|
| CRUD app, small team, unclear domain | Layered: routes → services → repositories. Keep it simple. |
| Real business rules (pricing, workflows, permissions) | Hexagonal / ports and adapters around a domain core |
| Several distinct business areas, one team or a few | Modular monolith with enforced module boundaries |
| Independent teams blocked on each other's deploys, or one part needs very different scaling/runtime/compliance | Extract that module as a service |
| Reads vastly outnumber writes with different shapes, or many read models | CQRS (separate read models), still often in one database |
| Audit trail is the product (ledgers, regulated history) | Event sourcing, in that bounded context only |

Microservices trade code complexity for operational complexity: network
failures, distributed transactions, versioned contracts, tracing, per-service
deploys. Do not pay that without the benefit.

## Procedure

### 1. Find the boundaries

- List the business capabilities (billing, catalogue, identity, notifications).
- For each: what data it owns, what language it uses ("account" in billing vs
  identity may differ — that is a bounded context boundary).
- Draw the dependencies. Cycles mean the boundary is wrong.

### 2. Lay out the code by module, then by layer

```
src/
  modules/
    billing/
      domain/          # entities, value objects, domain services, errors — pure code
      application/     # use cases: orchestrate domain + ports; transactions live here
      ports/           # interfaces: InvoiceRepository, PaymentGateway, Clock
      adapters/        # postgres repo, stripe gateway, http routes, queue consumers
      index.ts         # the ONLY public surface other modules may import
    identity/
  shared/              # truly generic: logging, config, result types
  main.ts              # composition root: wires adapters into use cases
```

Enforce the boundary with tooling, not discipline: `dependency-cruiser` or
ESLint `no-restricted-imports` / `eslint-plugin-boundaries` in TS,
`import-linter` in Python, Django apps with explicit service modules.

### 3. Ports and adapters in practice

```ts
// ports/payment-gateway.ts
export interface PaymentGateway { charge(customerId: string, cents: number, key: string): Promise<{ chargeId: string }> }

// application/pay-invoice.ts — framework-free, unit-testable with fakes
export function makePayInvoice(deps: { invoices: InvoiceRepository; gateway: PaymentGateway; uow: UnitOfWork }) {
  return async (cmd: { tenantId: string; invoiceId: string; actorId: string }) =>
    deps.uow.run(async (tx) => {
      const invoice = await deps.invoices.getForTenant(tx, cmd.tenantId, cmd.invoiceId); // tenant-scoped
      if (!invoice) throw new NotFound("invoice");
      invoice.assertPayableBy(cmd.actorId);                    // domain rule + authorization decision
      const { chargeId } = await deps.gateway.charge(invoice.customerId, invoice.amountCents, `inv-${invoice.id}`);
      invoice.markPaid(chargeId);
      await deps.invoices.save(tx, invoice);
    });
}

// adapters/http.ts — thin: parse, authenticate, call use case, map errors
app.post("/v1/invoices/:id/pay", requireUser, async (req, res) => {
  await payInvoice({ tenantId: req.user.tenantId, invoiceId: req.params.id, actorId: req.user.id });
  res.status(204).end();
});
```

```python
# FastAPI equivalent: use case gets ports via constructor; route only adapts HTTP
class PayInvoice:
    def __init__(self, invoices: InvoiceRepository, gateway: PaymentGateway, uow: UnitOfWork): ...
    def __call__(self, tenant_id: str, invoice_id: str, actor_id: str) -> None: ...

@router.post("/v1/invoices/{invoice_id}/pay", status_code=204)
def pay(invoice_id: str, user=Depends(current_user), uc: PayInvoice = Depends(get_pay_invoice)):
    uc(user.tenant_id, invoice_id, user.id)
```

Do not over-apply: a repository interface for a table nobody will ever swap is
fine to skip in a CRUD module. Apply ports where there is logic to test or an
external system to isolate.

### 4. Communication between modules

| Need | Use |
|---|---|
| Caller needs the answer now | In-process call to the module's public interface (monolith) or HTTP/gRPC with timeout (service) |
| Others should react, caller does not care | Domain event via transactional outbox |
| Multi-step business process across modules/services | Saga: orchestrated (a workflow engine like Temporal, or a state machine) or choreographed by events, with compensating actions |
| Bulk data for analytics | CDC (Debezium) or a replica, not API calls |

### 5. Transactional outbox

Writing to the DB and then publishing to a broker can lose or duplicate events
when a crash happens between the two. Write the event into an `outbox` table in
the same transaction, and relay it:

```sql
CREATE TABLE outbox (
  id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  topic text NOT NULL, key text NOT NULL, payload jsonb NOT NULL,
  created_at timestamptz NOT NULL DEFAULT now(), published_at timestamptz
);
-- relay loop (separate worker), at-least-once delivery:
SELECT * FROM outbox WHERE published_at IS NULL ORDER BY id LIMIT 100 FOR UPDATE SKIP LOCKED;
-- publish each, then UPDATE outbox SET published_at = now() WHERE id = ANY($1);
```

Consumers must be idempotent (dedupe on event id). See `caching-and-queues`.

### 6. When you do split a service

- Extract along an existing module boundary that already has its own tables.
- Strangler fig: route traffic for that capability to the new service gradually.
- The service owns its database. No shared tables, no cross-service joins.
- Contracts are versioned (OpenAPI / proto) and checked in CI (`buf breaking`, `oasdiff`).
- Every call has a timeout, retries only for idempotent operations, and a
  circuit breaker. Trace context propagates (see `observability-and-reliability`).
- Authenticate service-to-service calls (mTLS or signed tokens) and still
  authorize per request; an internal network is not a trust boundary.

### 7. CQRS and event sourcing, only when needed

CQRS: commands go through the domain model; queries read from denormalised read
models (a view, a materialised view, a search index) updated by events. Accept
eventual consistency in the UI explicitly. Event sourcing stores events as the
source of truth and rebuilds state by replay; it brings schema evolution of
events, snapshots, and projection rebuilds. Use it for ledgers and audit-heavy
domains, not as a default.

## Security Baseline

- Authorization decisions live in the application/domain layer and run on
  every request, with the tenant/owner passed explicitly into repository calls.
  Edge middleware alone is not enough.
- Adapters use parameterised queries; secrets are injected at the composition
  root from server-side config, never hard-coded or sent to clients.
- Validate input at the adapter edge (schemas), enforce invariants in the domain.
- Events and logs must not carry secrets or unnecessary PII.
- Load `attacker-mindset-web-security` and `vibe-coded-app-audit` for reviews.

## Pitfalls

- Distributed monolith: services that must deploy together and share a database.
- Anaemic domain plus fat controllers: the rules end up duplicated across handlers.
- Interfaces for everything, used once. Abstraction should pay for itself.
- Events named after CRUD (`InvoiceUpdated`) instead of facts (`InvoicePaid`).
- Publishing events before commit, or from inside a transaction that later rolls back.
- Synchronous call chains across 4+ services: availability multiplies down.
- A "shared" or "common" module that grows into a dumping ground and couples everything.

## Verification Checklist

- [ ] An ADR (`docs/adr/NNNN-title.md`: context, decision, consequences) records any new pattern or service split
- [ ] Boundary rules run in CI and pass: `npx depcruise src --config` / `lint-imports` (paste output)
- [ ] Domain/use-case unit tests run without a database or network (show the run)
- [ ] Integration tests cover each adapter against real infra (Testcontainers or docker compose)
- [ ] Outbox: test that a rolled-back transaction emits no event and a committed one emits exactly one record
- [ ] Consumers proven idempotent by delivering the same event twice in a test
- [ ] Cross-tenant access through a use case is rejected in a test

## Sources

- Hexagonal architecture (Alistair Cockburn): https://alistair.cockburn.us/hexagonal-architecture/
- Monolith First (Martin Fowler): https://martinfowler.com/bliki/MonolithFirst.html
- Strangler Fig: https://martinfowler.com/bliki/StranglerFigApplication.html
- Microservices patterns, transactional outbox, saga (Chris Richardson): https://microservices.io/patterns/
- CQRS (Martin Fowler): https://martinfowler.com/bliki/CQRS.html
- Architecture Decision Records: https://adr.github.io/
- Structure informed by wshobson/agents `architecture-patterns` and `microservices-patterns`
  (https://github.com/wshobson/agents/tree/main/plugins/backend-development/skills),
  MIT License, Copyright (c) 2024 Seth Hobson.
