---
name: database-schema-design
description: Design tables, keys, types, constraints and indexes for a new SQL database or feature. Use when modelling data. To change tables that hold live data use live-database-migrations.
---

# Designing database tables

Examples are for Postgres. Notes cover MySQL, SQL Server and SQLite where they differ.

## From questions to tables

1. Write down the ten or so questions the program will ask ("open orders of a customer, newest first") and the changes it makes. Tables that can't answer them simply are wrong.
2. List the things with their own identity and life: customer, order, product. Each is a table.
3. For each pair, ask in both directions: how many, and can it be none? Many-to-many needs a table of its own. As soon as the link has facts (quantity, since when, role), give it a proper name.
4. For each column, ask: what does it depend on? A customer's address in every order is wrong as a link and right as a record of where the parcel went. Copy values deliberately when history must not change: price, tax rate, address, name on an invoice.
5. Mark what must never happen (two active subscriptions, a negative quantity), and make the database refuse it.

## Types

| Content | Type | Not |
|---|---|---|
| Key | `bigint GENERATED ALWAYS AS IDENTITY` | `serial`, `int` for tables that grow |
| Key created by clients or shown in URLs | `uuid` with version 7: `uuidv7()` (Postgres 18) or from the app | UUID 4 as primary key in MySQL and SQL Server, where rows are stored in key order |
| Text | `text`, with a `CHECK` on length if there's a real limit | `varchar(255)` by habit |
| Money | Integer in the smallest unit, or `numeric(12,2)`, plus a currency column | `float`, `money` |
| Point in time | `timestamptz` | `timestamp` |
| Calendar day: birthday, due date | `date` | A timestamp at midnight |
| Future appointment | Local time plus zone name | Only UTC, since zone rules change |
| Few fixed values | `text` with `CHECK (status IN (...))`, or a lookup table if they have properties | `ENUM` type, from which values can't be removed |
| Yes or no | `boolean NOT NULL DEFAULT false`. Often `cancelled_at timestamptz` says more | |
| Loose, varying extras | `jsonb` | `jsonb` for fields you filter or join on |
| Files | Object storage plus a key in the table | Large binary columns |

If the public must not count your orders, a separate random public id next to the integer key works well.

## Constraints

Everything `NOT NULL` unless "unknown" is a real state. Put checks into the database, because import scripts and the second application will go around your code.

```sql
CREATE TABLE subscriptions (
  id           bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
  account_id   bigint NOT NULL REFERENCES accounts ON DELETE CASCADE,
  plan_id      bigint NOT NULL REFERENCES plans,
  seats        int NOT NULL CHECK (seats > 0),
  started_at   timestamptz NOT NULL DEFAULT now(),
  cancelled_at timestamptz,
  CHECK (cancelled_at >= started_at)
);
CREATE UNIQUE INDEX one_active_subscription ON subscriptions (account_id) WHERE cancelled_at IS NULL;
CREATE INDEX ON subscriptions (plan_id);
```

- **A unique index with a condition** expresses "only one active". MySQL has none: use a generated column that's null when inactive.
- `UNIQUE` allows several nulls. Add `NULLS NOT DISTINCT` (Postgres 15) if not.
- Emails: unique index on `lower(email)`.
- No overlapping bookings: `EXCLUDE USING gist (room_id WITH =, during WITH &&)` with the `btree_gist` extension. Postgres 18 also has `UNIQUE (room_id, during WITHOUT OVERLAPS)`.
- `ON DELETE`: `CASCADE` for parts (order lines), `RESTRICT` for things with a life of their own, `SET NULL` for a mention. Decide it for every foreign key.

## Indexes at the start

Primary keys and unique constraints have one. Add one to each foreign key, which Postgres and SQL Server don't do by themselves. Then one for each frequent question: columns compared with `=` first, the sort or range column last, such as `(customer_id, created_at DESC)`. That index also serves `customer_id` alone. Nothing more until you've measured.

## Designs that cause trouble

- **Comma-separated ids in a column.** Use a table.
- **`tag1`, `tag2`, `tag3`.** The same.
- **`owner_id` plus `owner_type`** pointing at various tables: no foreign key is possible. Use one nullable column per target with `CHECK (num_nonnulls(user_id, team_id) = 1)`, or a common parent table.
- **Key and value tables** for ordinary attributes. Every query becomes a chain of joins. Use columns, or `jsonb` for the part customers define.
- **One table for all lookup values.**
- **`deleted_at` everywhere.** Every query must remember it, and unique constraints break. Use it only if restoring is a feature, with partial indexes and a view. Otherwise delete, and write an audit table.
- **Calculated totals stored without a plan** for keeping them right. Calculate them, use a generated column, or update them in the same transaction.
- **Several applications writing the same tables.** Let one own them.

## Particular shapes

- **Tenants:** `tenant_id NOT NULL` in every table, first in the indexes, and included in the foreign key: `FOREIGN KEY (tenant_id, order_id) REFERENCES orders (tenant_id, id)`. Then a row can't point into another tenant.
- **Trees:** `parent_id` and a recursive query are enough for most. A path column (`ltree`) if you mostly read whole branches.
- **History:** a separate table of changes with who, when, and before and after. Or rows with `valid_from` and `valid_to` if the past is queried as often as the present.
- **State changes:** a status column plus a table of events when somebody will ask "since when?"
- **Order set by the user:** a text key for sorting (fractional index), so that one move changes one row.
- **Variants of a thing:** a table with a `kind` column and checks, up to a handful of special columns. Beyond that a base table with one table per kind.

## Names

One convention for everything: `snake_case`, tables all plural or all singular, `customer_id` for the key of a customer. No reserved words (`user`, `order`, `group`), as they'd need quoting forever. Units in the name: `timeout_ms`, `weight_g`.

## Check

- Write the SQL for each question from step 1. More than about four joins or a `DISTINCT` to remove doubles points to a mistake in the model.
- Insert the forbidden states and see every one refused, with the constraint named.
- Fill it with the size expected in two years (`generate_series`), run `ANALYZE`, and look at the plans of the three most frequent queries.
- Ask what happens when a customer is deleted, renamed or merged with another.
- Deliver it as a migration file in the project's tool, not as a loose script.
