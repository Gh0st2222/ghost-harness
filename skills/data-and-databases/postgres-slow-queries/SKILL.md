---
name: postgres-slow-queries
description: Find and fix slow PostgreSQL queries by reading EXPLAIN plans, choosing indexes and rewriting. Use when a query, page or job on Postgres is slow.
---

# Slow queries in PostgreSQL

## Find the query that costs the most

Total time matters more than the slowest single run. If `pg_stat_statements` is available:

```sql
SELECT calls, round(total_exec_time) AS total_ms, round(mean_exec_time::numeric, 2) AS mean_ms,
       rows / calls AS rows_per_call, left(query, 120) AS query
FROM pg_stat_statements ORDER BY total_exec_time DESC LIMIT 15;
```

- High `calls` with a mean under a millisecond is an N+1 loop in the application. Fix it there, by loading the rows in one query. An index won't help.
- One slow page with no slow query in the list means the time is spent waiting: check `pg_stat_activity` for `wait_event_type = 'Lock'` and for sessions `idle in transaction`.

## Get a plan you can trust

```sql
EXPLAIN (ANALYZE, BUFFERS, SETTINGS) SELECT ...;
```

- `ANALYZE` runs the statement. For `INSERT`, `UPDATE` or `DELETE`, wrap it in `BEGIN; ... ROLLBACK;`.
- Use real parameter values, and a common value as well as a rare one. The plan for a customer with 3 orders says nothing about the one with 3 million.
- Test on data of production size. On a small table Postgres reads the whole table on purpose, and that is right.
- Run it twice. The first run measures the disk, the second the plan.
- A prepared statement can switch to a generic plan after five executions. If the application is slow but your query is fast, compare with `SET plan_cache_mode = force_generic_plan;`.

## Read it

Read from the innermost node outwards and look for the first of these:

| In the plan | Meaning | Fix |
|---|---|---|
| `rows=10` estimated, `rows=50000` actual | Bad statistics, so every choice above is a guess | `ANALYZE table;`. If columns depend on each other: `CREATE STATISTICS s (dependencies, mcv) ON city, zip FROM t;` then `ANALYZE` |
| `Rows Removed by Filter` far above rows returned | The index doesn't cover the condition, or there is none | Index the filter columns |
| `Nested Loop` with inner `loops=` in the thousands | Fine for few rows, bad here. Actual time and rows are per loop, so multiply by `loops` | Correct the estimate first, then index the inner join column |
| `Sort Method: external merge Disk` | Sort didn't fit `work_mem` | An index that delivers the order, or a higher `work_mem` for that session only |
| `Heap Fetches` high on an `Index Only Scan` | Table not vacuumed recently | `VACUUM table;` and tune autovacuum for it |
| `Buffers: read` high for few rows | Table or index is bloated, or rows are scattered | Check dead rows in `pg_stat_user_tables` |

Costs are in arbitrary units. Compare times and buffers between plans, not costs.

## Choose the index

1. **Column order:** columns compared with `=` first, then the one used for range or `ORDER BY`. For `WHERE account_id = $1 AND created_at > $2 ORDER BY created_at DESC`, use `(account_id, created_at)`. Postgres reads it backwards, so `DESC` is needed only when the directions differ between columns.
2. **Always the same condition:** a partial index, `... ON jobs (run_at) WHERE status = 'pending'`. The query must contain that condition literally. `status = $1` doesn't match it in a generic plan.
3. **Expression in the query:** `WHERE lower(email) = $1` needs an index on `lower(email)`. A cast or function around the column, such as `created_at::date = '2026-05-01'`, blocks a plain index. Rewrite it as `created_at >= '2026-05-01' AND created_at < '2026-05-02'`.
4. **`LIKE '%word%'`:** a B-tree can't help. Use `pg_trgm` with `USING gin (col gin_trgm_ops)`. `LIKE 'word%'` needs `text_pattern_ops` unless the collation is `C`.
5. **`jsonb` containment and arrays:** GIN, and write the query with `@>`. `data->>'key' = 'x'` doesn't use a GIN index on `data`. It needs a B-tree on `(data->>'key')`.
6. **Foreign keys:** Postgres doesn't index the referencing column by itself. Without an index, deleting a parent row scans the whole child table.

Every index slows down writes and blocks heap-only updates on its columns, so before adding one look for an existing index you can extend. An index on `(a, b)` already serves queries on `a`.

In production use `CREATE INDEX CONCURRENTLY`. It can't run inside a transaction, so turn that off in the migration tool. If it fails it leaves an `INVALID` index behind: drop it and start again.

## Rewrites that often win

- **Paging:** `OFFSET 100000` reads and discards 100,000 rows. Continue from the last row: `WHERE (created_at, id) < ($1, $2) ORDER BY created_at DESC, id DESC LIMIT 50`, with an index on `(created_at, id)`.
- **Latest row per group:** with few groups and many rows each, use `CROSS JOIN LATERAL (SELECT ... ORDER BY ... LIMIT 1)` from the groups table, not `DISTINCT ON` over everything.
- **`NOT IN (subquery)`** can't become an anti-join, and returns nothing if the subquery yields a `NULL`. Use `NOT EXISTS`.
- **`OR` across different columns:** if the plan has no `BitmapOr`, split it into a `UNION`.
- **Counting for a pager:** ask for one row more than the page size to know if there is a next page. For a rough total read `reltuples` from `pg_class`.
- **Lists of ids:** `= ANY($1)` with one array parameter, not thousands of placeholders.

A CTE used once is folded into the query since version 12. `WITH x AS MATERIALIZED` is now the explicit way to prevent that, so don't add CTEs expecting a barrier.

## Version notes, checked against 19

- `EXPLAIN ANALYZE` includes `BUFFERS` by default since 18. Older servers need it spelled out.
- Since 18 a B-tree on `(a, b)` can serve a filter on `b` alone by skip scan if `a` has few distinct values. Don't rely on it for a column with many.
- JIT is off by default in 19. On older versions, a `JIT:` section that takes more time than the query itself is a reason to set `jit = off`.
- 19 adds `REPACK (CONCURRENTLY)` to shrink a bloated table while it stays in use. Earlier versions need `pg_repack`, since `VACUUM FULL` locks out readers.

## Confirm

Report time and buffers before and after, for the same parameters, second run each. Good: buffers drop by an order of magnitude and the estimates are within about ten times of the actual rows. Bad: only the time improved, which usually means the cache got warm. Then check that the application's other queries on this table haven't changed plan.
