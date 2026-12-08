# EXPLAIN Cheatsheet

Read a plan bottom-up and inside-out: the most indented nodes run first and feed
their parents. Each node line shows `(cost=startup..total rows=estimate width=bytes)`
and, with ANALYZE, `(actual time=first..last rows=actual loops=n)`.

Multiply `actual time` and `rows` by `loops` to get the real totals for a node
inside a nested loop.

## Scan nodes

| Node | What it does | Good or bad |
|---|---|---|
| Seq Scan | Reads every page of the table | Fine for small tables or when most rows match; bad for selective filters on big tables |
| Index Scan | Walks the index, fetches each matching heap row | Good for selective lookups and ordered reads |
| Index Only Scan | Answers from the index alone | Best; watch `Heap Fetches` (needs a fresh visibility map via VACUUM) |
| Bitmap Index Scan + Bitmap Heap Scan | Collects matching TIDs, reads heap pages in order | Good for medium selectivity, and for combining indexes (BitmapAnd/Or); `Recheck Cond` and `lossy` blocks mean work_mem was too small for an exact bitmap |
| Parallel Seq Scan | Seq scan split across workers | Can hide a missing index on large tables |

## Join nodes

| Node | Best when | Watch for |
|---|---|---|
| Nested Loop | Small outer side, indexed inner side | Large outer side with `loops` in the thousands |
| Hash Join | Larger unsorted inputs, equality joins | `Batches: > 1` means the hash spilled to disk (raise work_mem for the query) |
| Merge Join | Both inputs already sorted on the join key | Explicit Sort nodes feeding it |

## Other nodes

| Node | Notes |
|---|---|
| Sort | `Sort Method: quicksort Memory` is fine; `external merge Disk` spilled |
| Incremental Sort | Uses a partially matching index order; usually good |
| Limit | Stops early only if the child yields rows in order (index providing ORDER BY) |
| Aggregate / HashAggregate / GroupAggregate | HashAggregate can spill on PG 13+ (`Disk Usage`) |
| Memoize | Caches inner results of a nested loop (PG 14+) |
| Gather / Gather Merge | Parallel workers; compare `Workers Planned` vs `Workers Launched` |
| CTE Scan | CTEs are inlined since PG 12 unless `MATERIALIZED` or referenced twice |
| SubPlan | Correlated subquery executed per row; often rewrite as a join |

## BUFFERS

- `shared hit` pages came from Postgres cache; `shared read` came from the OS/disk.
- `temp read/written` means spills to disk (sorts, hashes).
- Compare total buffers before/after a change; it is more stable than time.

## Estimates vs actuals

If `rows` (estimate) and `actual rows` differ by 10x or more, the planner chose
its plan on wrong numbers. Fixes, in order:

1. `ANALYZE the_table;` (autovacuum may lag after bulk loads)
2. `ALTER TABLE t ALTER COLUMN c SET STATISTICS 1000; ANALYZE t;` for skewed columns
3. `CREATE STATISTICS s (dependencies, ndistinct, mcv) ON a, b FROM t; ANALYZE t;` for correlated columns
4. Rewrite the predicate so it is estimable (avoid functions wrapping columns)

## Useful settings for one session while diagnosing

```sql
SET track_io_timing = on;            -- I/O timings in BUFFERS output (may need superuser)
SET enable_seqscan = off;            -- diagnostic only: does an index plan exist at all?
SET work_mem = '64MB';               -- test whether a spill is the bottleneck
SET jit = off;                       -- JIT can add large overhead to short analytic queries
```

Never ship `enable_*` changes as a fix; they only tell you what the planner
could do.

## Prepared statements and generic plans

Drivers that prepare statements may switch to a generic plan after five
executions. If a query is fast in psql but slow from the app, compare with
`EXPLAIN (ANALYZE) EXECUTE stmt(...)` after `PREPARE`, or test
`SET plan_cache_mode = force_custom_plan`.
