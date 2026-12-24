---
name: rerunnable-data-pipelines
description: Build imports, syncs and scheduled data jobs that can stop, rerun and backfill without duplicates or gaps. Use for ETL, scrapers, API syncs and nightly jobs.
---

# Data jobs that can be repeated

It will stop in the middle, run twice, and be asked for last March again. Build so that all three are ordinary. The test is simple: running the job twice for the same period gives the same tables as running it once.

## Shape

1. **Fetch** and store the answer unchanged, with time and request: `raw/orders/2026-05-01/page-0003.json.gz`. If the transformation has a bug, you can repeat it without asking the source again, which may have changed or be limited.
2. **Transform** from the stored files, as a function of input only. No `now()` inside. Pass the period in as a parameter.
3. **Check** before publishing.
4. **Publish** in one step, so that readers see the old or the new state, never half of it.

For a small job these are four functions in a script. A scheduler with a web interface is worth it with about ten dependent jobs.

## Writing without duplicates

| Data | Way |
|---|---|
| Rows with a key from the source | `INSERT ... ON CONFLICT (source_id) DO UPDATE` |
| Facts for a period | Delete the period and insert it again, in one transaction |
| Small reference table | Load into a new table, then swap names in one transaction |
| Files | Write to a temporary name, then rename. Partition by period and replace whole partitions |
| No key available | Build one by hashing the fields that identify it, and record how many collide |

Appending without a key is the most frequent cause of doubled numbers.

With upserts, a late old version can overwrite a newer one: add `WHERE target.updated_at < excluded.updated_at`. If one batch contains the same key twice, Postgres refuses it, so reduce to the newest per key first.

## Reading only what's new

Keep the position (the highest `updated_at` or a cursor from the API) in a table, and write it **in the same transaction as the data**. Before it, a crash loses data. After it, a crash only repeats work.

- Read with an overlap: from the last position minus an hour, say. Rows are committed later than their timestamp says, and clocks differ. The upsert removes the repetitions.
- Many rows may share one timestamp. Continue with `(updated_at, id) > (x, y)`, not `updated_at > x`.
- Take the position from the data, not from your clock.
- **Deleted rows** never appear in "changed since". Use a deletion marker or a change feed, or compare the full list of ids once a day.
- Once a week, compare counts and sums per day with the source. Incremental loads drift.

Paging by number (`page=7`) skips and repeats rows if something changes meanwhile. Use a cursor, or sort by a fixed key.

## Asking a foreign service

- Obey its limit: read `Retry-After`, a small number of parallel requests, one client for all.
- Repeat on 429, 5xx and timeouts, with growing random pauses and a maximum. Never on 400, 401 or 404.
- Every request has a timeout.
- An answer of 200 with an empty list may be a fault. If yesterday had 5,000 rows and today none, stop, and don't delete anything.
- For web pages: look for an API or export first, respect the terms and `robots.txt`, keep the raw HTML, and make a missing field an error instead of an empty value.

## One bad record

Decide it beforehand. Put it aside with the reason (`rejected` table or file) and continue, up to a limit. Above, say, 1% stop, because the format has probably changed. Never log and forget.

## Checks before publishing

- Number of rows within the expected range, compared with the same weekday
- Key unique, required fields filled, references resolved
- Totals equal to the source where it offers them
- Newest record recent enough
- No unknown values in categories

If a check fails, the old state stays public and somebody is told. Wrong numbers that look right are worse than late ones.

## Running

- **Only one at a time.** Longer runs than the interval do happen. Use a lock: `pg_try_advisory_lock`, a lock file opened exclusively, or "Do not start a new instance" in Windows Task Scheduler.
- **Exit code** not 0 on failure, or the scheduler reports success.
- **One line per run** in a table: job, period, start, end, rows read, written and rejected, status, version of the code. This answers most questions later.
- **Alarm on absence:** a job that no longer starts sends no error. Let another place complain when the last success is too old.
- **Time zone:** schedules in local time skip or repeat an hour twice a year. Use UTC, and define "day" explicitly.
- **Memory:** process in pieces of fixed size. Test with ten times the data.

## Filling in the past

Every job takes `--from` and `--to`. The daily run is the same command with yesterday's date. For long periods go month by month, each its own transaction, noting what's finished, and more gently towards the source than usual. Old data may have an older format. Run one month first and compare it with known numbers.

Changing the logic means calculating the past again, or marking from when the new rule holds. Ask the user which one.

## Check

1. Run it twice for the same day. Compare counts and a checksum of the table: identical.
2. Kill it in the middle of writing and start again. Same result.
3. Run two at once. The second stops with a clear message.
4. Change one record at the source, and delete another. Both arrive.
5. Give it an empty answer and a broken record. It stops or puts them aside, as decided.

Report the command for a normal run, for a repeat and for a past period, and where to see the last success.
