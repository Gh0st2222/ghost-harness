---
name: http-api-design
description: Design REST or JSON endpoints - status codes, errors, pagination, partial updates, versioning. Use when adding or reviewing web API routes, whatever the framework.
---

# Designing an HTTP JSON API

Follow what the project's other endpoints do, even where you'd choose differently. One API with one mediocre convention is easier to use than one with two good ones. The defaults below are for new APIs and for gaps.

## Status codes that get mixed up

| Situation | Code |
|---|---|
| Malformed JSON, wrong type, missing field | 400. Use 422 only if the framework does so (FastAPI, Rails), but never both |
| Not signed in, token expired | 401 |
| Signed in, not allowed, and the caller may know the thing exists | 403 |
| Signed in, not allowed, and existence is private | 404, with the same body as a real 404 |
| Unique value taken, or the state forbids the action (ship a cancelled order) | 409 |
| `If-Match` doesn't fit the current version | 412 |
| Accepted, result comes later | 202 with the URL of a job resource |
| Created | 201 with `Location` and the full object |
| Deleted, or updated with nothing to say | 204 without a body |
| Too many requests | 429 with `Retry-After` |
| Your dependency failed or timed out | 502 or 504, not 500, so callers know a retry may help |

Never answer 200 with `{"error": ...}`. Clients, caches and monitoring all count it as success.

## Errors

Use one shape everywhere, including errors raised by the framework, the router and the proxy. RFC 9457 defines one, with content type `application/problem+json`:

```json
{
  "type": "https://api.example.com/problems/validation",
  "title": "Some fields are invalid",
  "status": 400,
  "code": "validation_failed",
  "errors": [{ "path": "lines[2].quantity", "code": "min", "message": "Must be at least 1" }],
  "requestId": "01J9..."
}
```

`code` is for programs and never changes. `title` and `message` are for people and may. Report all invalid fields at once. Internal text such as SQL, stack traces and host names goes in the log under the request id, not in the answer.

Test what a wrong URL, a wrong method, broken JSON and a body that is too large return. These usually still come back as the framework's HTML page.

## Lists

Wrap lists in an object: `{"items": [...], "nextCursor": "..."}`. A bare array has no room for the cursor.

Page by cursor by default. With `offset`, rows inserted while someone reads cause duplicates and gaps, and deep pages get slow. The cursor encodes the last sort key plus the id as a tie-breaker, is opaque to the client, and is absent on the last page. Offset is fine for a small admin table that needs page numbers.

Set a default limit (50) and a maximum (100 to 200), and clamp or reject above it. An endpoint without a limit works until the first big customer. Leave out `total` unless a screen shows it, because counting can cost more than the page.

Allow only named sort and filter fields, each with an index behind it.

## Changing things

- `PATCH` with a JSON body: a missing field means "leave it", `null` means "clear it". Your parser must tell the two apart. In many typed languages both become `null`, so a partial update wipes data. Test exactly that case.
- `PUT` replaces the whole object. If a client sends an object that lacks a field added last month, `PUT` erases it. Prefer `PATCH`.
- Return the updated object, as the server may have normalised it.
- Two people editing: send an `ETag` or `version`, require it on update, and answer 412 on mismatch. Without that the last one silently wins.
- State changes with rules are actions: `POST /orders/42/cancel`, not `PATCH {"status": "cancelled"}`, which invites every other transition too.
- For a `POST` that creates or charges, accept an `Idempotency-Key` header so that a repeat after a timeout returns the first result.
- For bulk requests, decide whether it's all or nothing. If partial success is possible, answer 200 with one result per item in input order.

## Fields

- Times as RFC 3339 in UTC, `2026-05-01T14:30:00Z`. Dates without a time as `2026-05-01`, never as midnight.
- Money as integer minor units plus currency, or a decimal string. Not a float.
- Ids as strings, even if they're numbers inside. JavaScript loses precision above 2^53, and you may change the kind of id later.
- Enumerations as strings, with the documented rule that clients must tolerate unknown values.
- Units in the name when there's any doubt: `timeoutMs`, `sizeBytes`.
- No secrets or personal data in URLs, because they end up in logs, browser history and `Referer`.
- Build responses from an explicit list of fields. Serialising the database row publishes the next column someone adds, such as `password_reset_token`. For the same reason, accept only named fields on input.

## Changing the API later

Safe: new endpoints, new optional input, new output fields. Breaking: removing or renaming, new required input, stricter validation, a changed default, sort order or error code.

Put the version in the path (`/v1/`) and raise it rarely. For a single breaking change, add the new field beside the old one, fill both, watch who still uses the old one, announce a date and send the `Deprecation` and `Sunset` headers, then remove it.

## Check

Write the OpenAPI document from the code or test the code against it, or the two drift apart. Then act as the client with `curl.exe -i`: a page through the whole list, the same `POST` twice, a `PATCH` with a missing field and with `null`, somebody else's id, and an expired token. For each, look at the code, the body shape and the headers.
