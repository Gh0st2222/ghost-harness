---
name: database-transactions
description: Prevent lost updates, double bookings, negative stock and deadlocks with transactions, locks and constraints. Use when two users or workers can change the same rows.
---

# Two users change the same row

A transaction alone doesn't prevent lost updates. At the default level (`READ COMMITTED` in Postgres, SQL Server and Oracle, `REPEATABLE READ` in MySQL) two transactions can both read stock 1, both decide "available", and both write.

## Choose the simplest tool that fits

| Situation | Tool |
|---|---|
| New value follows from the old one | One statement: `UPDATE items SET stock = stock - 1 WHERE id = $1 AND stock >= 1` and check that a row was changed |
| Something may exist only once | Unique constraint, and handle the error |
| Create or update | `INSERT ... ON CONFLICT (key) DO UPDATE` |
| No overlapping times | Exclusion constraint |
| Read, calculate in the program, write | `SELECT ... FOR UPDATE` |
| A person edits a form for minutes | Version column |
| Rule over several rows ("at least one admin") | Lock the parent row, or `SERIALIZABLE` with retries |
| Something that has no row | Advisory lock: `pg_advisory_xact_lock(hashtextextended($1, 0))` |
| Workers take jobs from a table | `FOR UPDATE SKIP LOCKED` |

Go down the list only when the line above doesn't fit. The first three need no thinking about isolation levels.

## Lock, then read, then decide

```sql
BEGIN;
SELECT balance FROM accounts WHERE id = 7 FOR UPDATE;
-- decide in the program
UPDATE accounts SET balance = 40 WHERE id = 7;
INSERT INTO ledger (account_id, amount) VALUES (7, -60);
COMMIT;
```

- The check belongs after the lock. Values read before it are old.
- `FOR UPDATE` doesn't lock rows that don't exist. Two transactions can both find nothing and both insert. That needs a unique constraint, or a lock on the parent row.
- Use `FOR NO KEY UPDATE` in Postgres if other tables refer to the row by foreign key. It lets inserts of children continue.
- `NOWAIT` or `lock_timeout` when a user is waiting for the answer.

## Version column

```sql
UPDATE docs SET body = $1, version = version + 1 WHERE id = $2 AND version = $3;
```

No row changed means that someone else was faster. Give the user both versions or reload, and never repeat it silently with the new number, because that's the lost update again. The version has to travel to the form and back.

## Isolation levels in Postgres

- `READ COMMITTED`: each statement sees the newest committed data. Two `SELECT`s in one transaction can differ.
- `REPEATABLE READ`: one picture for the whole transaction. Good for reports. A conflicting update fails with `40001`.
- `SERIALIZABLE`: the result is as if they'd run one after another. Fails with `40001` when that isn't possible, and all transactions involved must use it.

Both higher levels need code that repeats the whole transaction, including the reads. MySQL's `REPEATABLE READ` doesn't report the conflict: a plain `SELECT` shows the old picture, while `UPDATE` works on the newest. Use `FOR UPDATE` there.

Retry on `40001` and `40P01` (deadlock), 3 to 5 times, with a short random pause:

```ts
for (let attempt = 1; ; attempt++) {
  try { return await db.transaction(work); }
  catch (e) {
    if (!["40001", "40P01"].includes(e.code) || attempt === 5) throw e;
    await sleep(Math.random() * 50 * 2 ** attempt);
  }
}
```

`work` may run several times, so it must not send mail or charge a card.

## Deadlocks

Two transactions lock the same rows in a different order. The database ends one of them, and the log shows both statements. Remedies:

1. Same order everywhere: sort ids before updating several rows. `SELECT ... WHERE id = ANY($1) ORDER BY id FOR UPDATE`.
2. Short transactions, with the most contested row last.
3. In MySQL and SQL Server an index on the `WHERE` column, since otherwise many more rows are locked than changed.
4. Retry for the rest.

## Mistakes in program code

- **The statements don't use the transaction.** `await prisma.order.create()` inside `$transaction(async (tx) => ...)` instead of `tx.order.create()` runs outside. The same with a second connection from the pool. In review, follow the handle through every function called.
- **Network calls inside.** The lock is held as long as the payment service takes. Write "pending", commit, call, then record the result in a second transaction.
- **Effects that can't be undone:** a mail or message sent before the commit, and then it rolls back. Write it to an outbox table in the same transaction, and let a worker send it.
- **An error swallowed inside.** In Postgres everything after it fails with "current transaction is aborted" until the rollback. Use a savepoint if you expect the error, or `ON CONFLICT DO NOTHING`.
- **Promise.all on one connection.** It gains nothing and mixes up errors.
- **`idle in transaction`:** a path that ends without commit or rollback. Set `idle_in_transaction_session_timeout`.
- **A check in the application** ("is this email free?") as the only protection. It's good for the message to the user, and the constraint does the work.
- **A lock in memory** (`mutex`, `synchronized`) with more than one server process.

## A job queue in a table

```sql
UPDATE jobs SET status = 'running', started_at = now(), attempts = attempts + 1
WHERE id = (SELECT id FROM jobs WHERE status = 'ready' AND run_at <= now()
            ORDER BY run_at LIMIT 1 FOR UPDATE SKIP LOCKED)
RETURNING *;
```

Take the job in a short transaction and work outside it. Put jobs that have been running too long back to `ready`. A job can therefore run twice, so its effect must be repeatable.

## Check

Reproduce the conflict on purpose with two connections, not with luck: A begins and reads, B does its whole work and commits, A continues. Before the fix this shows the lost update. After it, A waits, fails or finds no row. Then run 50 parallel requests for a stock of 10, and count: exactly 10 successes, stock 0, 10 ledger rows. Mention what the user sees when they lose the race.
