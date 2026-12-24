---
name: database-tests-and-fixtures
description: Test code that uses a database against a real one, with fast isolation and readable test data. Use for repository or query tests, factories, seeds and fixtures.
---

# Tests with a real database

Test queries against the same engine and major version as production. SQLite in place of Postgres hides exactly what you want to find: types, `NULL` ordering, constraints, locks, JSON, upserts, case rules. A mocked repository tests nothing about the query.

## Get an engine

| Situation | Use |
|---|---|
| Docker available | Testcontainers, or a service in the CI job and a compose file locally |
| No Docker, JavaScript, Postgres | PGlite (`@electric-sql/pglite`), real Postgres in WebAssembly. One connection only, so it can't test locking |
| Production is SQLite | A file in a temporary folder. `:memory:` gives each connection its own empty database |
| A server is already installed | A separate database, with a name that ends in `_test` |

Let the test setup refuse to run if the database name doesn't end in `_test`. That one line prevents the worst accident here.

Speed up a throwaway Postgres with `-c fsync=off -c synchronous_commit=off -c full_page_writes=off`.

Build the schema by running the real migrations once per run, not with `create_all` or a separate schema file. That also tests the migrations.

## Isolate the tests

1. **Transaction per test, rolled back at the end.** Fastest, about a millisecond. The code under test must use the same connection. It doesn't work when that code commits by itself, uses several connections, or relies on `now()` changing, since `now()` is fixed for a transaction.
2. **Database per worker from a template.** `CREATE DATABASE test_3 TEMPLATE test_base` takes well under a second for a small schema. Needed for parallel runs, in combination with 1 or 3.
3. **Truncate before each test:** `TRUNCATE a, b, c RESTART IDENTITY CASCADE`. For code that commits. Do it before, not after, so that you can look at the data of a failed test.

If the code opens its own transaction inside the test's, use savepoints. In SQLAlchemy: `Session(bind=connection, join_transaction_mode="create_savepoint")`. Django's `TestCase` does it by itself.

Don't clean up by deleting particular rows. It gets forgotten on failure.

## Test data

Create what the test needs in the test, through a builder with sensible defaults, and state only what matters:

```ts
let n = 0;
export async function makeOrder(db: Db, over: Partial<NewOrder> = {}) {
  n++;
  const accountId = over.accountId ?? (await makeAccount(db)).id;
  return db.insert(orders).values({ number: `T-${n}`, status: "open", totalCents: 1000, ...over, accountId }).returning().then(r => r[0]!);
}

test("lists only overdue orders", async () => {
  const late = await makeOrder(db, { dueOn: "2026-04-30" });
  await makeOrder(db, { dueOn: "2026-05-01" });
  expect(await overdue(db, "2026-05-01")).toEqual([expect.objectContaining({ id: late.id })]);
});
```

- A shared `fixtures.sql` with everything grows until nobody can change it, because forty tests count its rows.
- Unique fields come from a counter, not from chance.
- Defaults should be dull and valid. A test that depends on a default value must set it itself.
- Always include rows that must *not* be found: another account, another status, deleted. A query without its `WHERE account_id` passes a test that has only one account.
- Insert through the same rules as the app where cheap, or tests build states that can't exist.
- Never use a copy of production. If the shape of real data is needed, generate it or replace names, addresses, tokens and free text, and check for leftovers.

For speed tests fill the table with `generate_series` and realistic skew (few large accounts, many small), then run `ANALYZE`. A hundred evenly spread rows tell you nothing about the plan.

## What to test

- Each query: finds the right rows, ignores the wrong ones, handles none, and returns a defined order.
- Constraints you rely on: insert the duplicate or orphan and expect the particular error code (`23505` unique, `23503` foreign key).
- Rollback: make the second step fail, then check that the first is gone.
- Concurrency, for booking or stock: two real connections. Start transaction A and stop it before the commit, start B, then let A finish, and check the outcome. Starting ten in parallel and hoping isn't reliable.
- Number of queries for list pages, to catch loops: count statements through the driver's log, and expect the same number for 2 and 20 rows.
- Migrations: apply up to the previous one, insert old data, apply the new one, check the data.

Don't test that the ORM can save and load.

## Traps

- Times: Postgres stores microseconds, JavaScript has milliseconds, so a saved value may differ from the one in memory. Compare what you read back.
- Sequences aren't rolled back. Don't expect `id = 1`.
- `ORDER BY` with equal values is random. Add the id.
- A pool that isn't closed keeps the runner alive. Close it in the global teardown.
- `CREATE DATABASE ... TEMPLATE` fails while someone is connected to the template.
- If the tests block each other, look at `pg_stat_activity` for `idle in transaction`: a test that failed without rolling back.

## Check

Run the suite in parallel and in random order, twice in a row without resetting anything. Then remove one condition from a `WHERE` in the product, and see a test fail. If none does, the "wrong" rows are missing from the data.
