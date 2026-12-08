# ORM and Migration Tool Recipes

Commands and gotchas per tool. Always read the generated SQL before applying.

## Prisma

```bash
npx prisma migrate dev --name add_due_at --create-only   # generate without applying
cat prisma/migrations/*_add_due_at/migration.sql          # read it
npx prisma migrate dev                                    # apply locally
npx prisma migrate deploy                                 # CI/production: applies pending, never generates
npx prisma migrate diff --from-migrations prisma/migrations --to-schema-datamodel prisma/schema.prisma --script  # drift check (some versions also need --shadow-database-url)
```

- Renames: Prisma generates drop + add. Use `--create-only` and edit the SQL to
  follow expand/contract.
- `CREATE INDEX CONCURRENTLY`: put it alone in its own migration file. A file
  with several statements is sent as one script, which Postgres runs as an
  implicit transaction, and CONCURRENTLY refuses to run inside a transaction.
- Map names explicitly with `@map` / `@@map` so code renames do not rename columns.
- Avoid `prisma db push` once data matters.

## Drizzle (drizzle-kit)

```bash
npx drizzle-kit generate --name add_due_at   # writes SQL into the migrations folder
npx drizzle-kit migrate                      # apply
npx drizzle-kit check                        # consistency of migration history
```

- Rename detection is interactive; answer carefully or edit the SQL.
- Write custom SQL migrations with `npx drizzle-kit generate --custom --name backfill_due_at`.
- `push` is for prototyping only.

## SQLAlchemy + Alembic

```bash
alembic revision --autogenerate -m "add due_at"
alembic upgrade head --sql      # print SQL without running (offline mode)
alembic upgrade head
alembic downgrade -1
alembic check                   # fails if models and DB differ (Alembic 1.9+)
```

- Autogenerate misses some things (renames, some type changes, server defaults,
  CHECK constraints depending on backend). Review every file.
- Concurrent index:

```python
def upgrade():
    with op.get_context().autocommit_block():
        op.create_index("invoices_due_at_idx", "invoices", ["due_at"], postgresql_concurrently=True)
```

- Set a lock timeout at the top of risky migrations: `op.execute("SET lock_timeout = '3s'")`.
- Do not import application models in migrations; use `sa.table()` / `op.execute`.

## Django

```bash
python manage.py makemigrations app_name
python manage.py sqlmigrate app_name 0042     # read the SQL
python manage.py migrate
python manage.py makemigrations --check --dry-run   # CI: fail if models changed without a migration
```

- Concurrent index on Postgres: `from django.contrib.postgres.operations import AddIndexConcurrently`
  and set `atomic = False` on the migration class.
- Data migrations use `RunPython(forwards, backwards)` with `apps.get_model(...)`,
  never a direct model import.
- Split "remove field" into two releases: first remove from model with
  `SeparateDatabaseAndState` (state only), then drop the column later.

## Raw SQL tools

| Tool | Notes |
|---|---|
| Flyway / Liquibase | Versioned SQL files, checksums detect edited migrations |
| dbmate, golang-migrate, sqitch | Plain up/down SQL; good for polyglot repos |
| Atlas | Declarative schema diffing plus linting for destructive changes |
| squawk | Lints Postgres SQL for locking hazards; run in CI on every migration |

## Backfill script template (Python, psycopg 3)

```python
import os, time, psycopg
with psycopg.connect(os.environ["DATABASE_URL"], autocommit=True) as conn:
    while True:
        cur = conn.execute("""
            UPDATE invoices SET due_at = created_at + interval '30 days'
            WHERE id IN (SELECT id FROM invoices WHERE due_at IS NULL
                         ORDER BY id LIMIT %s FOR UPDATE SKIP LOCKED)
        """, (5000,))
        print("updated", cur.rowcount, flush=True)
        if cur.rowcount == 0:
            break
        time.sleep(0.2)      # give replicas and autovacuum room
```
