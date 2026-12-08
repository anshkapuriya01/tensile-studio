---
name: observability-and-reliability
description: "Use when making a backend production-ready or debugging prod issues. Structured logs, OpenTelemetry, health checks, timeouts, rate limits, graceful shutdown."
version: 1.0.0
author: Tensile
license: MIT
category: backend
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: backend
    tags: [backend, observability, opentelemetry, logging, metrics, tracing, health-checks, timeouts, circuit-breaker, rate-limiting, graceful-shutdown, twelve-factor, slo]
    related_skills: [caching-and-queues, backend-architecture-patterns, postgres-query-performance, api-design, systematic-debugging]
---

# Observability and Reliability

A service is production-ready when you can tell what it is doing from the
outside, and when it degrades predictably instead of falling over. That needs
structured telemetry, bounded waits on every dependency, back-pressure, and a
clean start/stop lifecycle.

## When to Use

- Taking a service to production, or reviewing its readiness
- "It is slow / it fails sometimes" with no way to see why
- Adding a call to a database, cache, queue or third-party API
- Deploys drop requests, pods restart in loops, or one slow dependency takes everything down

## The Rules

```
1. EVERY OUTBOUND CALL HAS A TIMEOUT. No exceptions, including DB and LLM calls.
2. LOGS ARE STRUCTURED JSON WITH A TRACE ID, AND NEVER CONTAIN SECRETS.
3. LIVENESS IS CHEAP; READINESS CHECKS DEPENDENCIES.
4. SIGTERM MEANS DRAIN: stop accepting, finish in-flight, close pools, exit.
5. CONFIG COMES FROM THE ENVIRONMENT, validated at startup (twelve-factor).
6. PROVE IT: show the log line, the trace, the health responses, the 429.
```

## Procedure

### 1. Config and startup (twelve-factor)

- All config from env vars (or a secret manager injected as env). One build
  artifact runs in every environment.
- Validate at boot and crash early with a clear message if something is missing.

```ts
import { z } from "zod";
export const env = z.object({
  NODE_ENV: z.enum(["development", "test", "production"]),
  PORT: z.coerce.number().default(3000),
  DATABASE_URL: z.string().url(),
  OTEL_EXPORTER_OTLP_ENDPOINT: z.string().url().optional(),
}).parse(process.env);   // throws at startup, not at the first request
```

```python
from pydantic_settings import BaseSettings
class Settings(BaseSettings):
    database_url: str
    port: int = 8000
    log_level: str = "INFO"
settings = Settings()      # raises on missing/invalid env
```

### 2. Structured logging

- One JSON object per line to stdout; the platform ships it. No log files in containers.
- Fields: `timestamp`, `level`, `msg`, `service`, `env`, `trace_id`, `span_id`,
  `request_id`, `user_id`/`tenant_id` (IDs, not emails), `route`, `status`, `duration_ms`.
- Levels: `error` = someone should look; `warn` = degraded but handled;
  `info` = business events and request summaries; `debug` off in prod.
- Redact at the logger: `authorization`, `cookie`, `password`, `token`, `secret`, card data.

```ts
import pino from "pino";
export const logger = pino({
  level: process.env.LOG_LEVEL ?? "info",
  redact: ["req.headers.authorization", "req.headers.cookie", "*.password", "*.token"],
});
```

Python: `structlog` with the JSON renderer, or `python-json-logger`; Django via
`LOGGING` dict config. Inject trace IDs with the OpenTelemetry logging integration.

### 3. Traces and metrics with OpenTelemetry

Instrument with OpenTelemetry and export OTLP to a collector or vendor
(Grafana, Honeycomb, Datadog, New Relic, Jaeger). Start with auto-instrumentation
(HTTP server/client, DB drivers, Redis, queues), then add manual spans around
important business steps. Setup for Node, Next.js, FastAPI and Django:
`references/opentelemetry-setup.md`.

Minimum metrics (RED for services, USE for resources):

| Metric | Type | Labels (low cardinality only) |
|---|---|---|
| `http.server.request.duration` | histogram | route template, method, status class |
| Requests in flight | up-down counter | route |
| Dependency call duration and errors | histogram | dependency, operation |
| Queue depth, oldest message age, DLQ size | gauge | queue |
| DB pool in-use / waiting | gauge | pool |

Never use user IDs, raw URLs or request IDs as metric labels; that explodes
cardinality. Put them on spans and logs.

Define SLOs from these (for example "99.5% of `GET /v1/invoices` under 300 ms
over 28 days") and alert on error-budget burn rate, not on every spike.

### 4. Health checks

| Endpoint | Checks | Used by |
|---|---|---|
| `GET /livez` | Process is up and event loop responsive. No dependency calls. | Restart decisions (Kubernetes liveness) |
| `GET /readyz` | Can serve: DB ping, required caches, migrations applied; fails during drain | Load balancer / readiness |
| `GET /startupz` (optional) | Slow initialisation finished | Kubernetes startup probe |

A liveness check that pings the DB turns a DB blip into a restart storm. Keep
health endpoints unauthenticated but free of internal detail (status only).

### 5. Timeouts, retries, circuit breakers, bulkheads

| Mechanism | Rule of thumb |
|---|---|
| Timeout | Every call: connect + total. Set from the dependency's p99 plus margin, and shorter than your own caller's timeout |
| Deadline propagation | Pass the remaining budget downstream (gRPC deadlines, `AbortSignal`) |
| Retry | Only idempotent operations and transient errors, max 2–3, exponential backoff with jitter, and a retry budget so retries cannot multiply load |
| Circuit breaker | Open after a failure-rate threshold, fail fast, half-open probes. Libraries: `opossum` (Node), `pybreaker`/`purgatory` (Python), or the service mesh |
| Bulkhead | Separate pools/concurrency limits per dependency so one slow API cannot use every connection or worker |
| Fallback | Cached/stale value or degraded response, clearly marked |

```ts
const res = await fetch(url, { signal: AbortSignal.timeout(2000) });   // Node 18+ / edge runtimes
```

```python
async with httpx.AsyncClient(timeout=httpx.Timeout(2.0, connect=0.5)) as client:
    r = await client.get(url)
```

Also set server-side limits: DB `statement_timeout`, request body size limit,
server request timeout, keep-alive timeout above the load balancer's idle timeout.

### 6. Rate limiting and back-pressure

- Limit per identity (user, API key, tenant) and per IP for anonymous routes.
  Token bucket or sliding window in Redis so all instances share the counter
  (`rate-limiter-flexible`, `@upstash/ratelimit`, `slowapi`, `django-ratelimit`,
  or the gateway/CDN).
- Return `429` with `Retry-After` and a problem+json body. Optionally expose
  `RateLimit` / `RateLimit-Policy` headers (IETF draft).
- Stricter limits on login, sign-up, password reset, OTP, and expensive endpoints
  (search, exports, LLM calls).
- Shed load when saturated (concurrency limit returning 503) rather than queueing
  without bound.

### 7. Graceful shutdown

```ts
const server = app.listen(env.PORT);
let shuttingDown = false;
app.get("/readyz", (_req, res) => res.status(shuttingDown ? 503 : 200).json({ ok: !shuttingDown }));
process.on("SIGTERM", async () => {
  shuttingDown = true;                          // readiness fails, LB stops routing
  await new Promise((r) => setTimeout(r, 5000));  // let the LB notice (match its probe interval)
  server.close(async () => {                    // stop accepting, wait for in-flight
    await Promise.allSettled([db.end(), redis.quit(), otelSdk.shutdown()]);  // flush telemetry
    process.exit(0);
  });
  setTimeout(() => process.exit(1), 25_000).unref();   // hard stop before the platform's SIGKILL
});
```

Python: Uvicorn/Gunicorn handle SIGTERM; put cleanup in the FastAPI `lifespan`
context manager and set `--timeout-graceful-shutdown`. Run the app as PID 1 via
`exec` (or use `tini`) so signals arrive. Workers: stop polling, finish or
release the current job.

## Security Baseline

- Telemetry is a data leak path: redact secrets and tokens, avoid PII in logs,
  span attributes and metric labels.
- Health and metrics endpoints expose no secrets or versions of internals;
  `/metrics` is not public.
- Rate limiting backs up, but does not replace, server-side authorization on
  every request, parameterised queries and input validation.
- Secrets come from env/secret manager, never logged at startup (log which keys
  are set, not their values). See `attacker-mindset-web-security` and
  `vibe-coded-app-audit`.

## Pitfalls

- Default HTTP clients with no timeout (Node `fetch`, Python `requests`).
- Retrying at every layer: 3 retries x 3 layers = 27 calls to a struggling service.
- Logging the full request body "for debugging" and capturing passwords.
- Health check that always returns 200, or one that depends on a third-party API.
- `console.log` strings without context; impossible to query.
- Shutdown that exits immediately: in-flight requests get connection resets on every deploy.
- Telemetry not flushed on exit, so the trace of the crash is the one you lose.

## Verification Checklist

Run locally and include the real output:

```bash
docker run --rm -d -p 3001:3000 -p 4317:4317 -p 4318:4318 grafana/otel-lgtm   # local collector + UI
curl -si localhost:3000/livez; curl -si localhost:3000/readyz
curl -s localhost:3000/v1/invoices -H "Authorization: Bearer $T" >/dev/null; # then find the trace in the UI
for i in $(seq 1 50); do curl -s -o /dev/null -w '%{http_code} ' -X POST localhost:3000/api/login -d '{}' -H 'Content-Type: application/json'; done; echo   # 429s
# Graceful shutdown: start a slow request, send SIGTERM, the request must complete
curl -s localhost:3000/slow & sleep 0.5; kill -TERM <pid>; wait
```

- [ ] App refuses to start with a missing required env var (show the error)
- [ ] A request produces one JSON log line with `trace_id`, and no secrets (grep the output for `authorization`, `password`)
- [ ] The trace shows HTTP, DB and outbound spans for that request
- [ ] `/livez` 200 with DB stopped; `/readyz` 503 with DB stopped
- [ ] Each outbound client has an explicit timeout (grep the code; test with a stubbed slow dependency)
- [ ] Rate limit returns 429 + `Retry-After`
- [ ] SIGTERM drains in-flight requests and exits 0

## Sources

- The Twelve-Factor App: https://12factor.net/
- OpenTelemetry documentation: https://opentelemetry.io/docs/
- OpenTelemetry HTTP semantic conventions: https://opentelemetry.io/docs/specs/semconv/http/
- Google SRE book, Monitoring Distributed Systems and Handling Overload: https://sre.google/sre-book/monitoring-distributed-systems/
- AWS Builders' Library, Timeouts, retries and backoff with jitter: https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/
- Kubernetes probes: https://kubernetes.io/docs/tasks/configure-pod-container/configure-liveness-readiness-startup-probes/
- IETF RateLimit header fields draft: https://datatracker.ietf.org/doc/draft-ietf-httpapi-ratelimit-headers/
