---
name: retries-and-idempotency
description: Make calls to unreliable services safe to repeat - backoff, idempotency keys, webhooks, outbox. Use when adding retries, handling webhooks or stopping double charges and duplicate jobs.
---

# Retries that don't do things twice

A request can fail in three ways: it never arrived, it arrived and failed, or it worked and the answer got lost. The caller can't tell the last from the first. So make the operation repeatable before you add a retry.

## Which failures to repeat

| Retry | Don't retry |
|---|---|
| Connection refused or reset, DNS failure, timeout | 400, 401, 403, 404, 422, and 409 without `Retry-After`: the same request will fail again |
| 429, 503, and 500, 502, 504 if the operation is repeatable | Validation errors, "insufficient funds" |
| Database deadlock or serialisation failure: the whole transaction again | Unique violations, unless you handle them as "already done" |
| 401 once, after refreshing the token | Anything after the user cancelled |

`GET`, `PUT` and `DELETE` are repeatable by definition, provided the server implements them that way. `POST` isn't without a key.

## How to repeat

```python
def delay(attempt: int, base=0.5, cap=30.0) -> float:      # attempt = 0, 1, 2, ...
    return random.uniform(0, min(cap, base * 2 ** attempt))
```

- Full randomness, as here, spreads clients out. A fixed 1, 2, 4 seconds makes everyone who failed together come back together.
- `Retry-After` from the server wins over the formula. It holds seconds or an HTTP date.
- For a waiting user: 2 or 3 tries within their patience. For background jobs: about 10 tries over hours, then a list of failed jobs that somebody sees and can restart.
- Retry in one layer only. Three layers with three tries each make 27 calls against a service that's already struggling. Look whether the SDK already retries before adding your own, as most cloud and payment SDKs do.
- When most calls to a service fail, stop calling for a while instead of retrying each one.

## Make a write repeatable

In order of preference:

1. **Say the result, not the change.** `SET status = 'paid'` can run twice. `balance = balance - 10` can't.
2. **Let the caller choose the id.** Create the id before the first try, insert with it, and treat a duplicate as success.
3. **Natural unique key.** One invoice per customer and month is a unique index on `(customer_id, period)`.
4. **Idempotency key.** The client creates a random key per intention, meaning per click on "Pay" and not per attempt, and sends the same one with every retry. A key generated inside the retry loop is a common bug and has no effect.

Server side for the fourth:

```sql
CREATE TABLE idempotency (
  account_id bigint, key text, request_hash text NOT NULL,
  status int, body jsonb, created_at timestamptz NOT NULL DEFAULT now(),
  PRIMARY KEY (account_id, key));

INSERT INTO idempotency (account_id, key, request_hash) VALUES ($1, $2, $3)
ON CONFLICT DO NOTHING RETURNING key;
```

- A row came back: you're first. Do the work and store the response in the same transaction as the work.
- No row: read the stored one. Different `request_hash`, answer 422. Response present, return it. Still empty, answer 409 with `Retry-After`.
- Checking with `SELECT` and then inserting lets two parallel requests through. Only the unique key decides.
- If the first attempt crashed outside the transaction, the empty row would block forever. Let it expire after a few minutes.
- Delete keys after a day or more, longer than any client retries.

If the work includes a call to somebody else, such as a card payment, pass a key derived from yours on to them, because your transaction can't undo their side.

## Receiving webhooks

1. Read the raw bytes and check the signature over them. Parsing and serialising again changes the bytes, and the signature never matches. Compare in constant time, and reject timestamps older than five minutes.
2. Insert the event with its id under a unique constraint. A duplicate gets 200 and nothing more.
3. Answer 2xx at once, within a second or two, and process from the stored row. Slow handlers run into the sender's timeout and are sent again.
4. Expect events out of order and missing ones. `updated` can arrive before `created`. Treat the event as a hint and fetch the current object from the sender, or compare versions and ignore older ones.
5. Run a daily comparison with the sender's list to catch what never arrived.

## Database plus message

Saving an order and then publishing `order.created` fails between the two sooner or later. Write the message into an `outbox` table in the same transaction as the order. A worker reads it, publishes, and marks it as sent. It can crash after publishing, so messages may arrive twice, and consumers must cope.

Consumers record the message id and the effect in one transaction. "Exactly once" from a broker covers the broker, not your database or the email you send.

For effects that can't be repeated or checked, such as an email, choose which mistake is better. Mark it before sending and it may be missing. Mark it afterwards and it may come twice. For money, mark first and investigate. For reminders, mark afterwards.

## Check

Test the three failures separately, using a fake server:

- It fails twice, then works: one effect, three calls, growing pauses.
- It does the work, then drops the connection: one effect after the retry. This is the test that matters, and it's usually missing.
- It gets the same request 20 times in parallel: one effect, and identical answers or 409.

Then send the same webhook twice and in the wrong order, and compare the end state.
