---
name: app-threat-review
description: Review a whole app or design for how it could be abused and rank what to fix. Use for a security review, a threat model or "is this safe to launch?". Defensive only.
---

# Reviewing an app for abuse

The result is a short ranked list of real problems with evidence, not a catalogue of everything a scanner might say. Work on code and systems that belong to the user. Try things only on a local copy or a test system they've named.

## 1. Understand what's at stake (about a tenth of the time)

Answer from the code, and ask the user only for what isn't there:

- What would hurt? Other people's data, money, sending messages in the company's name, running code on servers or on users' computers, standstill.
- Who could try? Anyone on the internet, a signed-in customer against another, a former employee, a supplier's compromised package.
- What's exposed? List all entrances: routes, webhooks, uploads, queues, scheduled jobs, admin pages, storage buckets, desktop links (`myapp://`), local ports.

Draw the flow in a few lines and mark each border where trust changes: browser to server, server to third party, tenant to tenant, web page to native part. Problems sit at those borders.

```
browser ─► API ─► Postgres
             ├─► S3 (signed links)
             └─► worker ─► payment provider ─► webhook ─► API
```

## 2. Follow the dangerous paths

For each entrance ask four questions: who's asking, may they do it, is the input checked, what happens on failure or repetition?

Go through this list in order. It's sorted by how often it does real damage:

1. **Access to other people's records:** any route with an id and no owner in the query. Files, exports and live channels too.
2. **Entrances without sign-in** that should have it: admin, debug, internal, old versions, `/metrics`, GraphQL console, preview deployments.
3. **Secrets** in the repository, its history, the bundle, the installer or logs.
4. **Sign-in and recovery:** reset links, linking accounts by email, sessions that survive a password change, no limit on guesses.
5. **Input that becomes code:** SQL, shell, HTML, templates, deserialisation, addresses fetched by the server.
6. **Uploads** and how they're served back.
7. **Money and limits:** price or quantity taken from the client, negative amounts, coupon used twice in parallel, a webhook without a checked signature or processed twice, free trials without end.
8. **Costs and overload:** expensive calls (AI, SMS, email, image processing) without a limit per user. A page size of a million.
9. **Settings:** storage open to all, database reachable from the internet, CORS that reflects any origin with credentials, debug mode, default passwords.
10. **Dependencies and the way to production:** who can publish, workflows that run foreign code with secrets, unpinned actions.
11. **For desktop programs:** updates without a checked signature, web content with access to native functions, a service with high rights that takes orders from any program, DLLs loaded from a folder everyone can write to, custom links that start actions without asking.
12. **For AI features:** a model that reads foreign text and has tools or secrets.

Business logic isn't found by scanners. Read the three or four central actions line by line, and ask: "What if I skip this step, repeat it, do both at once, or send a number that isn't expected?"

## 3. Confirm each finding

Reproduce it locally with two test accounts, or show the complete path in the code from the entrance to the effect. If neither is possible, list it as "unconfirmed" and say what would confirm it. Look for a protection elsewhere (middleware, database policy, proxy) before you report. False alarms cost trust.

No destructive tests, no load tests and no tests against production without explicit agreement. Don't open real customers' data. If you find signs that someone has already used a hole, stop, tell the user at once, and preserve logs.

## 4. Rank

By damage times ease, in words:

| Level | Meaning |
|---|---|
| Critical | A stranger can read or change many people's data, take money or run code. Fix before anything else, and consider switching the feature off now |
| High | A signed-in user can do that to others, or a stranger to one person |
| Medium | Needs special circumstances or cooperation of the victim, or limited damage |
| Low | Makes another attack easier |

Missing headers, version numbers in responses and theoretical weaknesses without a path are low at most. Collect them in one line.

## 5. Write it up

Per finding:

> **Any customer can download any invoice** (critical, confirmed)
> `GET /api/invoices/:id/pdf` in `src/routes/invoices.ts:88` loads by id alone. Signed in as test user B, `GET /api/invoices/1041/pdf` returned user A's invoice.
> Fix: use `invoicesFor(session.accountId).find(id)`, as in the route above it. Add the refusal test. Check the access log for ids that don't belong to the account.

Then: what you looked at, what you didn't, and what's well done and should stay. If the question was "can we launch?", answer it: yes, no, or yes after these two fixes.

Don't write "the app is secure". Write "in these parts I found no way to ...".

## For a design without code

Take the same list of entrances and borders, and for each ask for the decision: where's the check, what's the default, how are rights withdrawn, how is it noticed, how is a key changed? Name the two or three decisions that are expensive to change later: how tenants are separated, where identity comes from, what's stored at all. Data that isn't collected can't be stolen.

## After the fixes

Repeat the exact request for each one, and search for the same pattern in the whole code, because a missing check in one route is seldom alone. Suggest one lasting measure per class: a shared query instead of thirty checks, a test over all routes, a scan in CI. For products with sensitive data or large sums, recommend an outside test, and say what your review can't replace.
