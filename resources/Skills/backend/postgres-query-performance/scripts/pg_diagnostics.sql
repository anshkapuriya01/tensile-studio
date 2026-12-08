-- pg_diagnostics.sql: read-only Postgres health and performance queries.
-- Usage: psql "$DATABASE_URL" -f pg_diagnostics.sql
-- Run as a role allowed to read pg_stat_* views (e.g. pg_monitor). Safe: SELECT only.

\echo '== Top 15 statements by total time (needs pg_stat_statements) =='
SELECT calls,
       round(total_exec_time)::bigint            AS total_ms,
       round(mean_exec_time::numeric, 2)          AS mean_ms,
       rows,
       left(regexp_replace(query, '\s+', ' ', 'g'), 120) AS query
FROM pg_stat_statements
ORDER BY total_exec_time DESC
LIMIT 15;

\echo '== Tables with many sequential scans on large row counts =='
SELECT relname, seq_scan, seq_tup_read, idx_scan, n_live_tup
FROM pg_stat_user_tables
WHERE n_live_tup > 10000
ORDER BY seq_tup_read DESC
LIMIT 15;

\echo '== Unused indexes (check over a long window; skip constraint-backing ones) =='
SELECT s.relname AS table, s.indexrelname AS index, s.idx_scan,
       pg_size_pretty(pg_relation_size(s.indexrelid)) AS size
FROM pg_stat_user_indexes s
JOIN pg_index i ON i.indexrelid = s.indexrelid
WHERE s.idx_scan = 0 AND NOT i.indisunique AND NOT i.indisprimary
ORDER BY pg_relation_size(s.indexrelid) DESC
LIMIT 15;

\echo '== Foreign keys without a leading index on the referencing column(s) =='
SELECT c.conrelid::regclass AS table, c.conname AS fk,
       pg_get_constraintdef(c.oid) AS definition
FROM pg_constraint c
WHERE c.contype = 'f'
  AND NOT EXISTS (
    SELECT 1 FROM pg_index i
    WHERE i.indrelid = c.conrelid
      AND (i.indkey::int2[])[0:array_length(c.conkey, 1) - 1] = c.conkey
  );

\echo '== Invalid indexes (failed CONCURRENTLY builds) =='
SELECT indexrelid::regclass AS index FROM pg_index WHERE NOT indisvalid;

\echo '== Dead tuples and autovacuum =='
SELECT relname, n_live_tup, n_dead_tup, last_autovacuum, last_autoanalyze
FROM pg_stat_user_tables
ORDER BY n_dead_tup DESC
LIMIT 10;

\echo '== Cache hit ratio per table (OLTP target: > 0.99) =='
SELECT relname,
       round(heap_blks_hit::numeric / nullif(heap_blks_hit + heap_blks_read, 0), 4) AS hit_ratio
FROM pg_statio_user_tables
ORDER BY heap_blks_read DESC
LIMIT 10;

\echo '== Connections by state =='
SELECT state, count(*) FROM pg_stat_activity GROUP BY state ORDER BY count(*) DESC;

\echo '== Long-running or idle-in-transaction sessions (> 1 min) =='
SELECT pid, state, now() - xact_start AS xact_age, wait_event_type, wait_event,
       left(query, 100) AS query
FROM pg_stat_activity
WHERE xact_start < now() - interval '1 minute'
ORDER BY xact_start;

\echo '== Blocked queries and who blocks them =='
SELECT pid, pg_blocking_pids(pid) AS blocked_by, left(query, 100) AS query
FROM pg_stat_activity
WHERE cardinality(pg_blocking_pids(pid)) > 0;
