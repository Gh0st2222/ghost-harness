---
name: caching-and-invalidation
description: Add a cache that doesn't serve wrong data - keys, expiry, invalidation, stampedes, HTTP cache headers. Use when adding caching or when users see stale data.
---

# Adding a cache that stays correct

Before adding one, measure what's slow. A missing index or a request in a loop is fixed at the source, and a cache on top would hide it. Cache when the work is expensive, repeated with the same input, and slightly old answers are acceptable.

Then write down one sentence: "A user may see a value that's up to N seconds old, except after their own change." N decides the design. If the answer is zero, as for balances, permissions and stock at checkout, don't cache the decision.

## The key

Every input that changes the result belongs in the key: tenant and user, role, language, currency, filters in a fixed order, page, and a version number for the format. The worst cache bug is showing one customer's data to another, and it's always a missing part of the key.

```
v3:acct:42:orders:status=open:sort=date:page=1
```

Raise `v3` whenever the shape of the stored value changes. During a deploy, old and new code read the same cache.

Object arguments need care. In JavaScript a `Map` keyed by `{id: 1}` never hits, because each object is a different key. Build a string.

## Keeping it right

Choose the first that fits:

1. **Content in the key.** Key by hash, version or `updated_at`. Nothing ever needs to be invalidated, and old entries simply age out. Best for files, rendered output and compiled things.
2. **Expiry only.** Fine when N seconds of delay are accepted. Add up to 10% random time so that entries stored together don't expire together.
3. **Delete on write, plus expiry as a safety net.** After the database commit, delete the key. Don't write the new value into the cache: two writers can finish in the opposite order and leave the older value there for good.

Even deleting has a gap. A reader loads the old value, a writer commits and deletes, then the reader stores the old value. The expiry limits the damage. If that isn't enough, store the row version with the value and refuse to replace a newer one.

Delete after the commit. If you do it inside the transaction, another request refills the cache with the old value before the commit is visible.

Lists and counts are the hard part, because one change affects many keys. Keep a version per group, such as `orders-version:42`, include it in each key, and raise it on any change in the group.

## Under load

- **Stampede:** when a popular key expires, hundreds of requests compute it at once. Let one compute while others wait for the same promise or future. Across servers use a short lock, or serve the old value while one refreshes.
- **Cache the promise, not the result,** inside one process, and remove it if it fails. Otherwise a single error is served until the expiry.
- **Missing values:** cache "not found" too, but briefly (30 to 60 seconds), or requests for nonexistent ids reach the database every time.
- **Bound the size.** A plain dictionary as a cache is a memory leak. Set a maximum number of entries with least-recently-used removal.
- **Cache down:** the application must work without it, only slower. Set a timeout of about 50 ms on cache calls and go to the source on failure. Check that the source can survive this.

## In-process traps

- The cached object is shared. If a caller sorts or edits it, everybody gets the edited one. Return a copy or something immutable.
- Python: `@lru_cache` on a method keeps every `self` alive and shares the limit between all instances. Use `cached_property`, or a module function with the id as argument. It has no expiry, and on an `async def` it stores a coroutine that can be awaited only once.
- With several servers or worker processes each has its own copy, so deleting in one doesn't affect the others. Users see the value flip between requests. Use a shared cache, or an expiry of a few seconds.

## HTTP

| Response | `Cache-Control` |
|---|---|
| File with a hash in its name | `public, max-age=31536000, immutable` |
| HTML page | `no-cache` with an `ETag` |
| Personal data | `private, no-cache`, or `no-store` if it must not be on disk |
| Public API result, 1 minute | `public, max-age=60, stale-while-revalidate=300` |

- `no-cache` means "store it, but ask before using it". `no-store` means "don't store it". They're regularly confused.
- Without any header, browsers and CDNs guess a lifetime from `Last-Modified`. Always set one.
- A year on a file whose name doesn't change can't be taken back. The browser won't ask again.
- `Vary: Accept-Language, Accept-Encoding` if the answer depends on them. `Vary: Cookie` effectively turns off a CDN.
- A CDN that caches a response with `Set-Cookie` gives one visitor's session to others. Send `private` on everything behind a login.
- `s-maxage` applies to shared caches only. Use it for a long time at the CDN that you can purge, with a short one in the browser that you can't.
- "It works after Ctrl+F5" points to a missing header on the HTML, or a service worker serving old files.

## Check

- Two users, two tenants and two languages ask for the same thing one after another, and each gets their own.
- Change a value and read it at once as the same user, then as another. Compare with the sentence at the top.
- Send 50 parallel requests on an empty cache, and count one computation.
- Stop the cache server, and the application still answers.
- Measure the hit rate and the response time before and after. Below about 50% hits, the cache costs more trouble than it saves, so reconsider the key or remove it.
