---
name: caching-and-queues
description: "Use when adding a cache, background job, queue or event consumer. Cache-aside with explicit invalidation, idempotent jobs, backoff with jitter, DLQs."
version: 1.0.0
author: Tensile
license: MIT
category: backend
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: backend
    tags: [backend, caching, redis, queues, background-jobs, bullmq, celery, sqs, retries, backoff, jitter, dead-letter, idempotency]
    related_skills: [postgres-query-performance, observability-and-reliability, backend-architecture-patterns, api-design]
---

# Caching and Queues

Caches trade freshness for speed; queues trade immediacy for reliability. Both
add failure modes (stale data, stampedes, duplicate delivery, poison messages).
Add them deliberately, with an invalidation plan and idempotent consumers.

## When to Use

- An endpoint is slow after the query itself has been fixed (`postgres-query-performance` first)
- Work that should not run in the request: emails, webhooks out, image processing, LLM calls, exports
- Integrating with a message broker (Redis, SQS, RabbitMQ, Kafka, NATS, Postgres-backed queues)
- Debugging stale data, duplicate jobs, stuck queues, or retry storms

## The Rules

```
1. EVERY CACHE ENTRY HAS A TTL AND AN INVALIDATION PATH.
2. CACHE KEYS INCLUDE EVERYTHING THAT CHANGES THE ANSWER (tenant, user, locale, version).
3. DELIVERY IS AT-LEAST-ONCE: every consumer is idempotent.
4. RETRIES USE EXPONENTIAL BACKOFF WITH JITTER, A CAP, AND A DEAD-LETTER DESTINATION.
5. PROVE IT: show hit/miss, a duplicate delivery handled once, and a job landing in the DLQ.
```

## Part 1: Caching

### Where to cache

| Layer | Good for | Invalidation |
|---|---|---|
| HTTP (`Cache-Control`, ETag, CDN) | Public, identical-for-everyone responses, static assets | TTL, purge API, versioned URLs |
| In-process (LRU map) | Tiny hot config, per-instance; very fast | TTL only; instances disagree briefly |
| Shared cache (Redis, Valkey, Memcached) | Computed results, sessions, rate limits | TTL + explicit delete on write |
| Database (materialised view, summary table) | Expensive aggregates | Scheduled or triggered refresh |
| Framework data cache (Next.js `fetch` cache, `unstable_cache`/`"use cache"`, Django cache framework) | Server components, views | Tag/path revalidation |

### Strategy

| Strategy | How | Use when |
|---|---|---|
| Cache-aside (default) | Read: cache → miss → DB → set. Write: DB → delete key | Most reads |
| Write-through | Write DB and cache together | Reads must be fresh right after write |
| Write-behind | Write cache, flush to DB async | Rarely; risk of data loss |
| Stale-while-revalidate | Serve stale, refresh in background | Latency matters more than freshness |

On write, **delete** the key rather than setting it: two concurrent writers
setting values can leave the older one cached.

```ts
// Cache-aside with ioredis, tenant-scoped key, TTL with jitter, stampede lock
async function getInvoiceSummary(tenantId: string) {
  const key = `v1:tenant:${tenantId}:invoice-summary`;
  const hit = await redis.get(key);
  if (hit) return JSON.parse(hit);
  const lock = await redis.set(`${key}:lock`, "1", "PX", 5000, "NX");     // one rebuilder at a time
  if (!lock) { await sleep(50); const again = await redis.get(key); if (again) return JSON.parse(again); } // else fall through and compute
  const value = await db.invoiceSummary(tenantId);                       // parameterised, tenant-scoped
  await redis.set(key, JSON.stringify(value), "EX", 300 + Math.floor(Math.random() * 60));
  await redis.del(`${key}:lock`);
  return value;
}
// on write: await db.updateInvoice(...); await redis.del(`v1:tenant:${tenantId}:invoice-summary`);
```

```python
# Django: low-level cache API, same rules
key = f"v1:tenant:{tenant_id}:invoice-summary"
summary = cache.get(key)
if summary is None:
    summary = compute_summary(tenant_id)
    cache.set(key, summary, timeout=300 + random.randint(0, 60))
# post_save / service layer: cache.delete(key)  (use transaction.on_commit so it runs after commit)
```

### Cache pitfalls

- **Stampede**: a hot key expires and 1,000 requests rebuild it. Use a lock,
  early probabilistic refresh, or stale-while-revalidate. Jitter TTLs.
- **Cross-user leaks**: key missing the user/tenant, or a CDN caching a
  personalised page. Personalised responses: `Cache-Control: private, no-store`.
- **Invalidating before commit**: a reader repopulates the old value. Invalidate
  after commit (`transaction.on_commit`, outbox, or post-commit hook).
- **Caching errors or empty results** forever. Short TTL for negatives.
- **Unbounded memory**: set `maxmemory` and an eviction policy (`allkeys-lru` for
  pure caches). Do not mix a cache and a durable queue in one Redis with eviction on.
- **Key version**: prefix keys (`v1:`) so a shape change can bump the version.

## Part 2: Background Jobs and Queues

### Choose the tool

| Stack / need | Tool |
|---|---|
| Node + Redis | BullMQ |
| Python + Redis/RabbitMQ | Celery, Dramatiq, RQ, arq (async) |
| Already on Postgres, moderate volume, want transactional enqueue | Graphile Worker / pg-boss (Node), Procrastinate (Python), `SKIP LOCKED` queue table |
| AWS | SQS (+ DLQ via redrive policy), EventBridge |
| Event streaming, replay, many consumers | Kafka, Redpanda, NATS JetStream |
| Long multi-step workflows with timers and compensation | Temporal, Inngest, AWS Step Functions |
| Serverless platforms | Platform queues (Vercel Queues, Cloudflare Queues), QStash |

### Producer rules

- Enqueue after the DB commit, or in the same transaction (Postgres-backed
  queue / outbox). Enqueuing before commit lets the worker read missing data.
- Payloads carry IDs, not full objects or secrets; the worker loads current state.
- Give each job a deterministic ID when duplicates are possible (BullMQ `jobId`,
  SQS FIFO `MessageDeduplicationId`).

### Consumer rules

```ts
// BullMQ worker: idempotent, bounded retries with backoff, failures kept for inspection
const worker = new Worker("emails", async (job) => {
  if (await db.processedJobs.exists(job.id)) return;             // duplicate delivery: no-op
  await sendEmail(job.data.userId, job.data.template, { idempotencyKey: job.id });  // timeout + provider-side dedupe
  await db.processedJobs.insert(job.id);                         // mark done only after success (unique constraint)
}, { connection, concurrency: 10 });
await queue.add("welcome", { userId }, {
  jobId: `welcome:${userId}`, attempts: 6,
  backoff: { type: "exponential", delay: 1000 },                 // add jitter via a custom backoff strategy if needed
  removeOnComplete: 1000, removeOnFail: false,
});
```

```python
# Celery: acks_late + idempotency + retry with backoff and jitter
@app.task(bind=True, acks_late=True, autoretry_for=(TransientError,),
          retry_backoff=True, retry_backoff_max=600, retry_jitter=True, max_retries=6)
def send_welcome(self, user_id: int):
    if ProcessedTask.objects.filter(task_id=self.request.id).exists():
        return                                                    # already processed
    send_email(user_id, "welcome", idempotency_key=self.request.id)
    ProcessedTask.objects.create(task_id=self.request.id)         # mark done only after success
```

Mark a job done only after the side effect succeeds; marking it first means a
failed attempt is skipped on retry. Make the side effect itself idempotent where
possible (pass an idempotency key to the payment/email provider) so a crash
between "side effect" and "mark done" is still safe. For DB-only side effects,
do the work and the "done" insert in one transaction.

### Retries

- Retry only transient errors (timeouts, 429, 5xx, connection reset). Do not
  retry validation errors or 4xx; send them straight to failed/DLQ.
- Delay = `min(cap, base * 2^attempt)` with full jitter: `random(0, delay)`.
  Without jitter, all failed jobs retry at once and hammer the dependency.
- Respect `Retry-After` from upstreams.
- Cap attempts; after the last one move to a dead-letter queue with the error.

### Dead-letter queues and operations

- Every queue has a DLQ (SQS redrive policy `maxReceiveCount`, RabbitMQ
  dead-letter exchange, BullMQ failed set, Celery failed-task store).
- Alert on DLQ depth > 0 and on queue age (oldest message), not just length.
- Provide a replay command that re-enqueues DLQ items after a fix.
- Visibility timeout (SQS) / lock duration (BullMQ) must exceed the job's
  worst-case run time, or the job runs twice concurrently.
- Graceful shutdown: stop taking new jobs, finish or release in-flight ones on
  SIGTERM (see `observability-and-reliability`).
- Ordering is not guaranteed unless you use a partitioned/FIFO queue keyed by
  entity. Design consumers to tolerate reordering (version numbers, timestamps).

## Security Baseline

- Workers are backends too: re-check authorization for the acting user/tenant
  when the job acts on their behalf; do not trust a role in the payload.
- Parameterised queries in workers and cache loaders.
- Redis/broker credentials and TLS settings live in server env; never expose
  Redis to the internet; enable AUTH/ACLs.
- Validate job payloads with the same schemas as API input (a queue is an input).
- Never put secrets or full PII in payloads or cache keys; they end up in logs
  and dashboards. See `attacker-mindset-web-security` and `vibe-coded-app-audit`.

## Verification Checklist

Run against local Redis/broker (e.g. `docker run -p 6379:6379 redis:7`) and
include the real output:

```bash
# Cache: miss then hit, and invalidation on write
curl -s -o /dev/null -w '%{time_total}\n' localhost:3000/v1/summary -H "Authorization: Bearer $T"
curl -s -o /dev/null -w '%{time_total}\n' localhost:3000/v1/summary -H "Authorization: Bearer $T"
redis-cli --scan --pattern 'v1:tenant:*' | head; redis-cli TTL "v1:tenant:$TENANT:invoice-summary"
curl -s -X PATCH localhost:3000/v1/invoices/$ID -H "Authorization: Bearer $T" -H 'Content-Type: application/json' -d '{"amount":200}'
redis-cli EXISTS "v1:tenant:$TENANT:invoice-summary"     # 0 after the write
```

- [ ] Hit/miss visible (timings, logs, or a cache hit metric), TTL set on every key
- [ ] Two tenants never share a cache key (test)
- [ ] Same job delivered twice produces one side effect (test)
- [ ] A permanently failing job ends in the DLQ/failed set after N attempts with backoff (test or log output)
- [ ] Worker shuts down cleanly on SIGTERM without losing the in-flight job
- [ ] Queue depth, age and DLQ metrics exist and alert

## Sources

- AWS Builders' Library, Timeouts, retries and backoff with jitter: https://aws.amazon.com/builders-library/timeouts-retries-and-backoff-with-jitter/
- AWS Architecture Blog, Exponential Backoff and Jitter: https://aws.amazon.com/blogs/architecture/exponential-backoff-and-jitter/
- Redis key eviction: https://redis.io/docs/latest/develop/reference/eviction/
- BullMQ docs: https://docs.bullmq.io/
- Celery task options: https://docs.celeryq.dev/en/stable/userguide/tasks.html
- Amazon SQS dead-letter queues: https://docs.aws.amazon.com/AWSSimpleQueueService/latest/SQSDeveloperGuide/sqs-dead-letter-queues.html
- RFC 9111 HTTP Caching: https://www.rfc-editor.org/rfc/rfc9111
