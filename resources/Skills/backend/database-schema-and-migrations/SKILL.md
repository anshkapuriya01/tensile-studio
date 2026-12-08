---
name: database-schema-and-migrations
description: "Use when modelling tables or writing a schema migration. Normalise, constrain, index, and ship zero-downtime expand/contract migrations."
version: 1.0.0
author: Tensile
license: MIT
category: backend
platforms: [linux, macos, windows]
metadata:
  tensile:
    category: backend
    tags: [backend, database, schema, migrations, postgres, mysql, prisma, drizzle, sqlalchemy, alembic, django, zero-downtime]
    related_skills: [postgres-query-performance, api-design, backend-architecture-patterns, auth-implementation, test-driven-development]
---

# Database Schema and Migrations

The schema outlives every service that talks to it. Let the database enforce the
invariants (types, NOT NULL, foreign keys, unique and check constraints), and
change it with migrations that never take the app down.

## When to Use

- Designing tables for a new feature
- Adding, renaming, or dropping columns/tables, changing types, adding indexes
- Backfilling data, splitting a table, or moving to multi-tenancy
- Reviewing a migration PR, or a migration that locked production

## The Rules

```
1. CONSTRAINTS IN THE DATABASE: app validation is not enough under concurrency.
2. EVERY CHANGE IS A MIGRATION FILE in version control. No hand edits in prod.
3. BACKWARD COMPATIBLE: the old app version must work against the new schema.
4. EXPAND, MIGRATE, CONTRACT: never rename or drop in the same deploy that stops using it.
5. TEST ON REAL DATA SIZES and show the migration output and timings.
```

## Procedure: Modelling

1. **List the entities and their invariants in plain words** ("an invoice
   belongs to exactly one tenant; invoice numbers are unique per tenant").
2. **Normalise to 3NF by default.** Each fact lives in one place. Denormalise
   later only for a measured read problem, and keep the source of truth.
3. **Choose keys.** Surrogate primary keys (`bigint generated always as identity`
   internally, or UUIDv7 if IDs are created client-side or exposed). Add natural
   uniqueness as separate unique constraints.
4. **Encode invariants as constraints:**

```sql
CREATE TABLE invoices (
  id          uuid PRIMARY KEY DEFAULT gen_random_uuid(),   -- uuidv7() on PG 18+
  tenant_id   uuid NOT NULL REFERENCES tenants(id) ON DELETE CASCADE,
  number      text NOT NULL,
  status      text NOT NULL DEFAULT 'draft' CHECK (status IN ('draft','sent','paid','void')),
  amount_cents bigint NOT NULL CHECK (amount_cents >= 0),
  currency    char(3) NOT NULL,
  created_at  timestamptz NOT NULL DEFAULT now(),
  updated_at  timestamptz NOT NULL DEFAULT now(),
  UNIQUE (tenant_id, number)
);
CREATE INDEX invoices_tenant_created_idx ON invoices (tenant_id, created_at DESC);
```

5. **Index for the queries you will run.** Every foreign key you join or delete
   through needs an index (Postgres does not create one automatically). Composite
   index column order: equality columns first, then range/sort columns.

### Type choices

| Data | Use | Avoid |
|---|---|---|
| Money | `bigint` minor units or `numeric(19,4)` | `float`, `real`, `money` |
| Timestamps | `timestamptz` (store UTC) | `timestamp` without zone |
| Short strings | `text` + CHECK on length | `varchar(255)` by habit |
| Enumerations | `text` + CHECK, or a lookup table | Postgres `ENUM` if values change often (removing values is hard) |
| Semi-structured extras | `jsonb` for genuinely variable attributes | `jsonb` for core fields you filter/join on |
| Booleans with a lifecycle | `status` enum or `deleted_at timestamptz` | multiple booleans that can contradict |

### Relationship patterns

| Shape | Pattern |
|---|---|
| One-to-many | FK on the many side + index |
| Many-to-many | Join table with composite PK `(a_id, b_id)` and an index on `(b_id)` |
| Polymorphic ("comment on post or photo") | Separate nullable FKs + CHECK exactly one set; avoid `(type, id)` columns without FKs |
| Soft delete | `deleted_at`, partial unique index `WHERE deleted_at IS NULL`; consider an archive table instead |
| Multi-tenant | `tenant_id` on every tenant-owned table, leading column in indexes, Row Level Security (see `auth-implementation`) |
| Audit/history | Append-only history table or event log, written in the same transaction |

## Procedure: Zero-Downtime Migrations

Deploys roll out gradually, so old and new code run together against one schema.
Use expand/contract:

| Change | Safe sequence |
|---|---|
| Add column | Add nullable (or with constant default, which is instant on PG 11+) → deploy code writing it → backfill in batches → add NOT NULL via `CHECK ... NOT VALID` + `VALIDATE` |
| Rename column | Add new → dual-write → backfill → read from new → stop writing old → drop old (separate deploys) |
| Change type | Same as rename, via a new column |
| Drop column | Stop reading it (ORM ignores it) → deploy → drop in a later migration |
| Add index | `CREATE INDEX CONCURRENTLY` (outside a transaction) |
| Add FK | `ADD CONSTRAINT ... NOT VALID` then `VALIDATE CONSTRAINT` |
| Add unique | `CREATE UNIQUE INDEX CONCURRENTLY` then `ADD CONSTRAINT ... UNIQUE USING INDEX` |
| Drop table | Remove all code references → deploy → rename to `_deprecated` → drop later |

### Lock safety (Postgres)

Most `ALTER TABLE` forms take an `ACCESS EXCLUSIVE` lock. If a long query holds a
conflicting lock, your ALTER waits, and every new query queues behind it. Always:

```sql
SET lock_timeout = '3s';          -- fail fast instead of queueing the whole app
SET statement_timeout = '15min';
ALTER TABLE invoices ADD COLUMN due_at timestamptz;
```

Retry on lock timeout. Backfill in batches with a pause, never one giant UPDATE:

```sql
UPDATE invoices SET due_at = created_at + interval '30 days'
WHERE id IN (SELECT id FROM invoices WHERE due_at IS NULL LIMIT 5000);
-- loop from a script until 0 rows; each batch is its own transaction
```

Lint migrations with `squawk` (Postgres) to catch unsafe statements before review.

## ORM and Tool Recipes

Commands for Prisma, Drizzle, SQLAlchemy/Alembic, Django and raw SQL tools
(including how to make each one do `CONCURRENTLY`) are in
`references/orm-migration-recipes.md`. Key points:

- Generate the migration, then **read the generated SQL**. ORMs happily emit a
  drop-and-recreate for a rename.
- Never edit a migration that has already run anywhere shared. Add a new one.
- Separate schema migrations from large data backfills.
- Prisma `db push` and Drizzle `push` are for prototypes; use migrate files for
  anything with real data.

## Security Baseline

- The app connects with a least-privilege role (DML only); migrations run with a
  separate owner role. The app role must not be able to `DROP` or `ALTER`.
- Parameterised queries everywhere, including in backfill scripts.
- Connection strings and passwords live in server-side env/secret stores, never
  in the repo or client bundles.
- Tenant isolation is enforced on every query (`tenant_id` filter or RLS),
  plus server-side authorization per request. See `auth-implementation`,
  `attacker-mindset-web-security` and `vibe-coded-app-audit`.
- Treat PII columns deliberately: minimise, encrypt where needed, and include
  them in deletion paths.

## Pitfalls

- Missing index on a foreign key: slow joins and very slow parent deletes.
- `NOT NULL` added in one step on a big table: full scan under exclusive lock.
- `CREATE INDEX CONCURRENTLY` inside a transaction: it errors; most migration
  tools wrap in a transaction by default. A failed concurrent build leaves an
  `INVALID` index; drop it and retry.
- Renaming a column the running app still reads: instant 500s.
- Using the ORM model class inside an old migration: the model changes, the
  migration breaks. Use raw SQL or the migration tool's historical model.
- `ON DELETE CASCADE` on data you legally need to keep. Decide per relationship.
- Timezone-naive timestamps compared across servers.

## Verification Checklist

Run against a local or disposable database and include the real output:

```bash
# Apply from scratch and from the previous release
dropdb --if-exists app_test && createdb app_test && <migrate command> && <test command>
# Up/down round trip if the tool supports it
alembic upgrade head && alembic downgrade -1 && alembic upgrade head
# Lint unsafe Postgres DDL
squawk migrations/*.sql
# Confirm the shape and the indexes
psql "$DATABASE_URL" -c '\d+ invoices'
# Confirm no invalid indexes remain
psql "$DATABASE_URL" -c "SELECT indexrelid::regclass FROM pg_index WHERE NOT indisvalid;"
```

- [ ] Migration applies cleanly on an empty DB and on a copy of the previous schema
- [ ] Generated SQL was read; no accidental drop/recreate
- [ ] Old app version still works against the new schema (run its tests or smoke checks)
- [ ] Constraint violations are rejected by the DB (try an insert that breaks each one)
- [ ] Every FK used in joins/deletes has an index
- [ ] Large-table changes use CONCURRENTLY / NOT VALID + VALIDATE and a lock_timeout
- [ ] Backfill timed on realistic row counts

## Sources

- PostgreSQL docs, ALTER TABLE and locking: https://www.postgresql.org/docs/current/sql-altertable.html, https://www.postgresql.org/docs/current/explicit-locking.html
- PostgreSQL CREATE INDEX CONCURRENTLY: https://www.postgresql.org/docs/current/sql-createindex.html#SQL-CREATEINDEX-CONCURRENTLY
- Squawk migration linter: https://squawkhq.com/
- Expand/contract (parallel change): https://martinfowler.com/bliki/ParallelChange.html
- Prisma Migrate: https://www.prisma.io/docs/orm/prisma-migrate
- Drizzle Kit: https://orm.drizzle.team/docs/kit-overview
- Alembic: https://alembic.sqlalchemy.org/
- Django migrations: https://docs.djangoproject.com/en/stable/topics/migrations/
