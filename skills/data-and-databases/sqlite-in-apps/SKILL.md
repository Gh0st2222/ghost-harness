---
name: sqlite-in-apps
description: Use SQLite inside a desktop, mobile or server app - pragmas, locking, migrations, backup, types. Use for "database is locked", choosing settings or storing app data.
---

# SQLite inside an application

## On every connection

```sql
PRAGMA journal_mode = WAL;        -- stored in the file
PRAGMA synchronous = NORMAL;      -- with WAL: no corruption after a power cut, but the last commits may be lost
PRAGMA foreign_keys = ON;         -- off by default, for each connection
PRAGMA busy_timeout = 5000;       -- wait instead of failing at once
```

All except `journal_mode` must be repeated for each new connection, so put them where connections are created. Use `synchronous = FULL` when a confirmed change must survive a power cut. Check with `PRAGMA foreign_keys;`. It silently does nothing inside a transaction or if the library was built without it.

Run `PRAGMA optimize;` before closing, or every few hours in a long-running program.

## "database is locked"

There is one writer at a time, for the whole file. With WAL, readers and the writer don't block each other.

1. **No `busy_timeout`:** the first conflict fails. Set it.
2. **It fails at once, in spite of the timeout:** the transaction started with a read and then wanted to write, while someone else had written in between. Waiting can't help there. Start writing transactions with `BEGIN IMMEDIATE`. In better-sqlite3: `db.transaction(fn).immediate()`. In Python: `isolation_level="IMMEDIATE"`. In rusqlite: `transaction_with_behavior(TransactionBehavior::Immediate)`.
3. **A transaction stays open:** a network call or user input inside it, or a `SELECT` whose results weren't read to the end or closed.
4. **Many writers:** use one connection for writing, with a queue or mutex, and several for reading. This is the best design for servers and desktop apps alike.
5. **Another program** has the file open: a viewer, a virus scanner, a second instance.

Thousands of single inserts are slow because each is a transaction with a disk flush. Put them into one transaction, and the same work is often a hundred times faster.

## Where the file goes

- In the user's data folder: `%LOCALAPPDATA%\Vendor\App` on Windows. Not beside the program, and not in Documents.
- Never on a network share or in a folder synchronised by OneDrive or Dropbox. Locking doesn't work there, WAL can't, and the file gets damaged.
- `app.db-wal` and `app.db-shm` belong to it. The `-wal` file holds committed data. Whoever copies or deletes only `app.db` loses or damages data.

## Backup

Copying the file while it's in use isn't a backup. Use one of these:

- `VACUUM INTO 'backup.db';` makes a compact, consistent copy, as one statement. The target must not exist.
- The backup function of your library (`db.backup()` in Python, better-sqlite3 and rusqlite), which works in steps.

Then test the copy: `PRAGMA integrity_check;` must return `ok`, and `PRAGMA foreign_key_check;` nothing.

If a file is damaged, keep the original, and use the shell: `sqlite3 broken.db ".recover" | sqlite3 new.db`.

## Types

SQLite takes any type in any column, unless the table is `STRICT`:

```sql
CREATE TABLE notes (
  id         INTEGER PRIMARY KEY,
  title      TEXT NOT NULL,
  pinned     INTEGER NOT NULL DEFAULT 0 CHECK (pinned IN (0, 1)),
  created_at TEXT NOT NULL DEFAULT (strftime('%Y-%m-%dT%H:%M:%fZ', 'now'))
) STRICT;
```

- `INTEGER PRIMARY KEY` is the row's own key, and fills in by itself. `INT PRIMARY KEY` isn't the same. `AUTOINCREMENT` only prevents reuse of old ids and costs time.
- Dates: ISO text in UTC in one fixed format, or an integer in milliseconds. One of them, in all tables. `CURRENT_TIMESTAMP` gives `2026-05-01 10:00:00` without `T` or zone, and JavaScript reads that as local time.
- Money as integer cents.
- `"name"` in double quotes becomes a string if there's no such column. A typing error then passes unnoticed. Single quotes for text.
- `LIKE` ignores case only for A to Z, as does `NOCASE`. `ä` and `Ä` differ. Store a normalised column if you need more.
- `length()` counts characters, and sorting goes by code point, unless the program registers a collation.

For search in text use FTS5 instead of `LIKE '%x%'`. An FTS table with `content='notes'` needs triggers to stay up to date.

## Migrations in an installed app

The user may come from any older version, offline, without a chance to repair anything.

```python
version = db.execute("PRAGMA user_version").fetchone()[0]
if version > len(MIGRATIONS):
    raise SystemExit("This file was made by a newer version of the app.")
for n in range(version, len(MIGRATIONS)):
    db.execute("BEGIN IMMEDIATE")
    try:
        for statement in MIGRATIONS[n]:
            db.execute(statement)
        db.execute(f"PRAGMA user_version = {n + 1}")
        db.execute("COMMIT")
    except BaseException:
        db.execute("ROLLBACK")
        raise
```

In Python open the connection with `isolation_level=None` for this, and avoid `executescript`, which commits first. Make a copy with `VACUUM INTO` before the first change. Never change an old migration.

`ALTER TABLE` can add, rename and drop columns. For everything else (type, constraints, foreign keys) build a new table: switch `foreign_keys` off *before* the transaction, create the new table, copy, drop the old one, rename the new one, recreate indexes and triggers, run `foreign_key_check`, commit, and switch it on again. Rename the new one into place, not the old one out of the way, since that would redirect references.

## Speed

- `EXPLAIN QUERY PLAN SELECT ...`: `SCAN` on a large table where you expected `SEARCH ... USING INDEX` means that an index is missing.
- Prepare statements once and reuse them.
- `PRAGMA cache_size = -64000;` is 64 MB, and helps with large files.
- Images under about 100 kB can live in the database. Store larger ones as files beside it, with the name in a column.
- On the UI thread every query blocks. Use a worker or an async layer.

## When not

Several machines writing, many concurrent writers, or fine-grained access rights call for a server database. One server with a few hundred writes per second is fine for SQLite.

## Check

Test with a file from every released version (keep one of each in the repository). Kill the process during a write and open the file again. Start two processes that write at once for ten seconds, and expect no "locked" error and the right count.
