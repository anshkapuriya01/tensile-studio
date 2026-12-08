---
name: postgres-query-performance
description: "Use when a Postgres query, endpoint or page is slow. Measure with pg_stat_statements and EXPLAIN ANALYZE, fix indexes/N+1/pooling, prove the speedup."
version: 1.0.0
author: Tensile (adapted from wshobson/agents sql-optimization-patterns)
license: MIT
category: backend
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: backend
    tags: [backend, postgres, sql, performance, explain, indexes, n-plus-one, connection-pooling, pg_stat_statements]
    related_skills: [database-schema-and-migrations, caching-and-queues, observability-and-reliability, systematic-debugging]
---

# Postgres Query Performance

Slow database work is found by measuring, not guessing. Find the queries that
cost the most total time, read their plans, change one thing, and show the
before and after plan and timing.

## When to Use

- An endpoint, job, or page is slow and the database is a suspect
- CPU or IO on the database is high, or connections are exhausted
- Reviewing a PR that adds queries in loops, new list endpoints, or new indexes
- Before adding a cache: fix the query first, then cache if still needed

## The Rules

```
1. MEASURE FIRST: pg_stat_statements or traces tell you which query matters.
2. EXPLAIN (ANALYZE, BUFFERS) on realistic data, never on an empty dev table.
3. ONE CHANGE AT A TIME, re-measure after each.
4. SHOW REAL PLANS AND TIMINGS before and after. Never claim a speedup you did not run.
```

## Procedure

### 1. Find the expensive queries

```sql
CREATE EXTENSION IF NOT EXISTS pg_stat_statements;  -- needs shared_preload_libraries = 'pg_stat_statements'
SELECT calls, round(total_exec_time) AS total_ms, round(mean_exec_time, 2) AS mean_ms,
       rows, round(100 * total_exec_time / sum(total_exec_time) OVER (), 1) AS pct,
       left(query, 120) AS query
FROM pg_stat_statements ORDER BY total_exec_time DESC LIMIT 15;
```

Sort by total time first (frequent cheap queries add up, the N+1 signature is
huge `calls` with tiny `mean_ms`), then by mean time. More diagnostic queries in
`scripts/pg_diagnostics.sql`.

From the app side: enable query logging with timings (`DEBUG=prisma:query`,
SQLAlchemy `echo=True`, Django Debug Toolbar or `connection.queries`), or read
OpenTelemetry DB spans. Count queries per request.

### 2. Read the plan

```sql
EXPLAIN (ANALYZE, BUFFERS, VERBOSE, SETTINGS)
SELECT * FROM invoices WHERE tenant_id = $1 AND status = 'sent' ORDER BY created_at DESC LIMIT 50;
```

`ANALYZE` executes the statement; wrap writes in `BEGIN; ... ROLLBACK;`.
Use `auto_explain` to capture plans of slow queries in production logs.

What to look at, in order:

| Signal | Meaning | Usual fix |
|---|---|---|
| `Seq Scan` on a big table with a selective filter | No usable index | Index matching the WHERE (+ ORDER BY) |
| `rows=` estimate far from `actual rows` (10x+) | Bad statistics or correlated columns | `ANALYZE table`; `CREATE STATISTICS` for correlated columns; raise stats target |
| `Rows Removed by Filter` large | Index does not cover the filter | Composite or partial index |
| `Sort` with `external merge Disk` | Sort spills | Index providing the order, or more `work_mem` for that query |
| `Nested Loop` with large outer side | Planner expected few rows | Fix estimates; check join columns are indexed |
| `Buffers: shared read` high | Reading from disk | Better index, fewer columns, more cache |
| `Heap Fetches` high on Index Only Scan | Visibility map stale | `VACUUM`; check autovacuum |
| Large `Planning Time` | Many partitions/joins | Prepared statements, fewer partitions touched |

Paste plans into https://explain.dalibo.com or https://explain.depesz.com to
read them faster. Full node-by-node cheatsheet: `references/explain-cheatsheet.md`.

### 3. Choose the index

| Index | Use for |
|---|---|
| B-tree (default) | Equality, ranges, ORDER BY, prefix `LIKE 'abc%'` (with `text_pattern_ops` or C collation) |
| Composite B-tree | Equality columns first, then range/sort column: `(tenant_id, status, created_at DESC)` |
| Partial | Hot subset: `WHERE deleted_at IS NULL`, `WHERE status = 'pending'` |
| Covering (`INCLUDE`) | Enable index-only scans for a few extra selected columns |
| Expression | `lower(email)`, `(data->>'sku')` — query must use the same expression |
| GIN | `jsonb` containment `@>`, arrays, full-text `tsvector`, trigram `pg_trgm` for `ILIKE '%x%'` |
| GiST / SP-GiST | Geometry, ranges, exclusion constraints, nearest-neighbour |
| BRIN | Huge append-only tables ordered by time |
| HNSW / IVFFlat (pgvector) | Vector similarity search |

Build on live tables with `CREATE INDEX CONCURRENTLY`. Every index slows writes
and uses memory; remove unused ones (`idx_scan = 0` in `pg_stat_user_indexes`
over a long window, and not backing a constraint).

### 4. Fix query shapes

- **N+1**: one query per row in a loop. Load in one go.

```ts
// Prisma: bad — one query per invoice
for (const inv of invoices) inv.customer = await prisma.customer.findUnique({ where: { id: inv.customerId } });
// good — one query with a join/batch
const invoices = await prisma.invoice.findMany({ where: { tenantId }, include: { customer: true }, take: 50 });
```

```python
# SQLAlchemy 2.x
stmt = select(Invoice).where(Invoice.tenant_id == tid).options(selectinload(Invoice.customer)).limit(50)
# Django
Invoice.objects.filter(tenant_id=tid).select_related("customer").prefetch_related("lines")[:50]
```

- **Offset pagination on big tables** scans and discards rows. Use keyset:
  `WHERE (created_at, id) < ($1, $2) ORDER BY created_at DESC, id DESC LIMIT 50`
  with an index on `(tenant_id, created_at DESC, id DESC)`.
- **`SELECT *`** pulls wide columns (jsonb, text) you do not need and blocks
  index-only scans. Select the columns you use.
- **Functions on indexed columns** (`WHERE date(created_at) = ...`, `lower(email) = ...`)
  skip plain indexes. Rewrite as a range or add an expression index.
- **`OR` across columns** often prevents index use. Try `UNION ALL` of two indexed queries.
- **`NOT IN (subquery)`** with NULLs is wrong and slow; use `NOT EXISTS`.
- **`COUNT(*)` for page totals** on big tables is expensive. Return `has_more`
  or use an estimate from `pg_class.reltuples`.
- **Long transactions** hold locks and block vacuum. Keep transactions short and
  never wait on network calls inside one.

### 5. Connections and pooling

Each Postgres connection is a process using several MB. Too many connections is
slower, not faster.

| Setup | Do |
|---|---|
| Long-running Node/Python server | App-side pool sized roughly to (DB cores x 2–4) total across all instances |
| Serverless / edge functions | PgBouncer (transaction mode), Supabase Supavisor, Neon pooler, or RDS Proxy; use the pooled URL |
| PgBouncer transaction mode | Avoid session state (`SET`, advisory locks, `LISTEN`); prepared statements need PgBouncer 1.21+ with `max_prepared_statements` |

Set `statement_timeout` and `idle_in_transaction_session_timeout` on the app role
so a runaway query cannot hold the database.

### 6. Health of the database

- Autovacuum keeping up? Check `n_dead_tup` and `last_autovacuum` in `pg_stat_user_tables`.
- Cache hit ratio for hot tables should be high (over ~99% on OLTP).
- Lock waits: `pg_stat_activity` where `wait_event_type = 'Lock'`, and
  `pg_blocking_pids(pid)`.

## Security Baseline

- Optimisation never justifies string-built SQL. Keep parameters (`$1`, `%s`,
  `:name`), including in raw queries added for speed.
- Diagnostic views can expose other users' query text; run them as an admin role,
  not the app role, and never expose them via an API.
- Do not paste production plans containing customer data into public tools;
  redact literals first.
- Keep server-side authorization and tenant filters intact when rewriting
  queries. See `attacker-mindset-web-security` and `vibe-coded-app-audit`.

## Pitfalls

- Testing on a table with 100 rows: the planner rightly picks a Seq Scan.
- Adding an index per slow query until writes crawl. Prefer one composite index
  that serves several queries.
- Trusting `EXPLAIN` without `ANALYZE`: estimates are not measurements.
- First-run vs warm-cache timings. Run each query a few times and report both.
- Caching a slow query instead of fixing it; the cache miss path still melts the DB.
- ORMs that lazy-load in templates or serializers: the N+1 hides outside the handler.

## Verification Checklist

Include the real output of each step in the report:

- [ ] Top queries from `pg_stat_statements` (or trace) identifying the target
- [ ] `EXPLAIN (ANALYZE, BUFFERS)` before, on realistic row counts
- [ ] The change (index migration, query rewrite, eager load)
- [ ] `EXPLAIN (ANALYZE, BUFFERS)` after, with execution time and buffers compared
- [ ] Query count per request before/after for N+1 fixes (test that asserts the count, e.g. `django_assert_num_queries`)
- [ ] Endpoint timing before/after: `curl -o /dev/null -s -w '%{time_total}\n' localhost:3000/v1/invoices` (several runs) or `npx autocannon -d 10 http://localhost:3000/v1/invoices`
- [ ] New indexes built `CONCURRENTLY` and valid

## Sources

- PostgreSQL: Using EXPLAIN: https://www.postgresql.org/docs/current/using-explain.html
- PostgreSQL index types: https://www.postgresql.org/docs/current/indexes-types.html
- pg_stat_statements: https://www.postgresql.org/docs/current/pgstatstatements.html
- auto_explain: https://www.postgresql.org/docs/current/auto-explain.html
- Use The Index, Luke: https://use-the-index-luke.com/
- PgBouncer features: https://www.pgbouncer.org/features.html
- Structure informed by wshobson/agents `sql-optimization-patterns`
  (https://github.com/wshobson/agents/tree/main/plugins/developer-essentials/skills/sql-optimization-patterns),
  MIT License, Copyright (c) 2024 Seth Hobson.
