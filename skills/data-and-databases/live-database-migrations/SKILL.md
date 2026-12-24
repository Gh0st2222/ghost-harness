---
name: live-database-migrations
description: Change tables that are in use without downtime or data loss - locks, backfills, expand and contract. Use for any migration on a production database, mainly Postgres and MySQL.
---

# Changing tables that are in use

Two dangers: a lock that stops the application, and a moment when the running code and the schema don't fit together. The first is solved by the form of the statement, the second by the order of the steps.

## The order: expand, move, contract

During every deployment the old and the new version of the code run at the same time. So each schema change must work with both. Renaming a column takes five releases, not one statement:

1. **Expand:** add the new column, nullable, without touching the old one.
2. **Write both:** the code writes old and new, and reads the old one.
3. **Backfill:** copy existing rows in batches, then verify.
4. **Read the new one.** Keep writing both, so that going back stays possible.
5. **Contract:** stop writing the old one. Drop it in a later release, after a time agreed with the user.

Removing something runs in reverse: first the code stops using it (also in ORM models, since many ORMs name every column in `SELECT` and `INSERT`), then you drop it.

If the user can accept a short maintenance window, say so. It's often cheaper than five releases for a small internal tool.

## The lock queue in Postgres

An `ALTER TABLE` that needs only a millisecond still waits for every running transaction on that table, and everything that comes after waits behind it. One forgotten report then stops the whole application. Therefore put this at the start of each migration, and retry when it fails:

```sql
SET lock_timeout = '3s';
SET statement_timeout = '15min';
```

Look for old transactions beforehand: `SELECT pid, now() - xact_start AS age, state, left(query, 80) FROM pg_stat_activity WHERE xact_start < now() - interval '1 minute' ORDER BY xact_start;`

## Which statements are harmless in Postgres

| Change | Safe form |
|---|---|
| Add a column | Fine when nullable or with a constant default. A default such as `gen_random_uuid()` rewrites the table |
| Create an index | `CREATE INDEX CONCURRENTLY`, outside a transaction. If it fails, an `INVALID` index remains: drop it and repeat |
| Drop an index | `DROP INDEX CONCURRENTLY` |
| `NOT NULL` | Postgres 18: `ADD CONSTRAINT x_nn NOT NULL x NOT VALID`, then `VALIDATE CONSTRAINT`. Before: `ADD CONSTRAINT ... CHECK (x IS NOT NULL) NOT VALID`, `VALIDATE`, `SET NOT NULL`, then drop the check |
| Foreign key, check | `ADD CONSTRAINT ... NOT VALID`, then `VALIDATE CONSTRAINT` in a separate transaction |
| Unique constraint | Unique index concurrently, then `ADD CONSTRAINT ... UNIQUE USING INDEX name` |
| `varchar(50)` to `varchar(100)` or `text` | Fine |
| `int` to `bigint`, `text` to `date`, and most others | Rewrites the table under a full lock. Use a new column and the five steps |
| Rename a table or column | Quick, but breaks running code. Five steps, or a view with the old name |
| Drop a column | Quick. The danger is in the code, and the data is gone |
| Shrink a bloated table | Postgres 19: `REPACK (CONCURRENTLY)`. Before that the `pg_repack` extension. Not `VACUUM FULL` |

**MySQL 8:** ask for the harmless way explicitly, and the statement fails if it isn't possible: `ALTER TABLE t ADD COLUMN c int, ALGORITHM=INSTANT;` or `ALGORITHM=INPLACE, LOCK=NONE`. For the rest use `gh-ost` or `pt-online-schema-change`. DDL can't be rolled back, so put one change into each migration.

**SQL Server:** `WITH (ONLINE = ON)` for indexes depends on the edition.

## Backfill

Never `UPDATE big_table SET ...` in one go. It holds locks, fills the log and lets replicas fall behind.

```sql
WITH batch AS (
  SELECT id FROM orders WHERE id > :last_id ORDER BY id LIMIT 5000
), done AS (
  UPDATE orders o SET total_cents = round(o.total * 100)
  FROM batch b WHERE o.id = b.id AND o.total_cents IS NULL
)
SELECT max(id) FROM batch;      -- next :last_id, null when finished
```

- Commit each batch, aim for under a second, and pause between them. Stop when replicas lag.
- Remember the last id, so that it can continue after an interruption, and make it harmless to repeat.
- Run it as a script or job, not in the migration that blocks the deployment.
- Start it only when the new code already writes both columns, or rows that arrive in the meantime are missed.

Verify by counting: `SELECT count(*) FROM orders WHERE total_cents IS DISTINCT FROM round(total * 100);` must return 0.

## Before running

1. Read the SQL the tool generates (`alembic upgrade head --sql`, `prisma migrate diff`, `dotnet ef migrations script`). Generators turn a rename into drop and add, which deletes the data.
2. Run it on a copy with production size, note the time, and hold a transaction open beside it to see how it waits.
3. Check that the backup is recent and that somebody has restored one before.
4. Write down for each step how to go back. After dropping a column or changing data in place, the only way is the backup. A `down` script that recreates an empty column isn't a way back.
5. Migrations run once, from one place, before the new code starts. With several instances starting together, use the tool's lock.

Never edit a migration that has already run somewhere. Add a new one.

Running it against production is the user's decision. Prepare the commands, name the risk, and wait for the go-ahead, unless they've already given it for exactly this.

## Check

- While it runs, watch waiting sessions: `SELECT count(*) FROM pg_stat_activity WHERE wait_event_type = 'Lock';`
- Run the old version of the code's tests against the new schema. That's the state in the middle of the deployment.
- Afterwards: no invalid indexes (`SELECT indexrelid::regclass FROM pg_index WHERE NOT indisvalid;`), no constraints left unvalidated (`SELECT conname FROM pg_constraint WHERE NOT convalidated;`), and the count from above at 0.
