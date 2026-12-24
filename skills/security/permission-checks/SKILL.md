---
name: permission-checks
description: Enforce who may see or change what - ownership, roles, tenants, admin actions. Use when adding multi-user features, or when changing an id in a URL shows someone else's data.
---

# Who may do what

The most common serious hole in web applications is a route that checks that you're signed in but not whether the record is yours. Hidden buttons, hard-to-guess ids and checks in the browser aren't protection.

## Put the check into the query

```sql
SELECT * FROM invoices WHERE id = $1 AND account_id = $2;
```

`account_id` comes from the session, never from the request. No row means 404, both for "doesn't exist" and "not yours", so that nobody can find out which ids exist. Use 403 when the user may know about the thing but not do this to it.

Loading by id first and comparing afterwards works, but gets forgotten in one of thirty places. Make the unsafe way hard to write:

- a repository or query helper that can't be created without the account: `forAccount(session.accountId).invoices.find(id)`
- in Postgres row level security as a second net:

```sql
ALTER TABLE invoices ENABLE ROW LEVEL SECURITY;
ALTER TABLE invoices FORCE ROW LEVEL SECURITY;
CREATE POLICY tenant ON invoices USING (account_id = current_setting('app.account_id')::bigint);
```

Set `SELECT set_config('app.account_id', $1, true)` in each transaction. The `true` limits it to that transaction. Without it, a pooled connection carries the value to the next user. Superusers and roles with `BYPASSRLS` ignore policies, and so does the table's owner without `FORCE`, so the application needs an ordinary role. Views run with the rights of their owner, unless created `WITH (security_invoker = true)`.

## One place that decides

```ts
export function can(user: User, action: Action, doc: Doc): boolean {
  if (doc.accountId !== user.accountId) return false;
  switch (action) {
    case "read":   return doc.visibility === "account" || doc.ownerId === user.id || user.role === "admin";
    case "edit":   return !doc.locked && (doc.ownerId === user.id || user.role === "admin");
    case "delete": return user.role === "admin";
    default:       return action satisfies never;
  }
}
```

- Ask for the action, not the role: `can(user, "delete", doc)`, not `if (user.role === "admin")` in the handlers.
- Refuse by default. A new route without a declared rule must fail, not be open. Test that by listing all routes.
- The interface asks the same function to decide what to show, and the server decides again.
- Owner plus two or three roles are enough for most products. Bring in an engine for relations (OpenFGA, SpiceDB, Cedar) only for sharing with nested groups and folders.

## Where checks are missing

Go through these for every kind of record:

1. **Other methods:** `GET` is protected, `PATCH` and `DELETE` aren't.
2. **Ids inside the body:** `{ "projectId": 9 }` when creating a task. Check the target as well as the thing itself.
3. **Fields the user may not set:** `role`, `accountId`, `price`, `isVerified`, passed on through `update(req.body)`. List the permitted fields.
4. **Nested paths:** `/projects/1/tasks/77` checks project 1, while task 77 belongs to project 2. Query with both.
5. **Lists, search, counts, autocomplete, exports, reports.** They return many records and get tested least.
6. **Bulk actions:** every id in the list, not only the first.
7. **Files:** a public storage link to a private document. Use signed links with a short life, or stream through your check.
8. **Live channels:** WebSocket subscriptions and events, checked at joining, and again when rights are withdrawn.
9. **GraphQL:** each resolver, since the same object can be reached by many paths. Server actions and RPC functions are open endpoints as well.
10. **Background jobs** that run with full rights on an id from a user.
11. **Old versions, mobile and internal routes,** `/admin` without a check on the server.
12. **Caches:** a personal answer stored under a key without the user, or by a CDN.
13. **AI features:** a tool or search over documents must use the rights of the person asking.

## Roles and invitations

- Nobody may give more rights than they have. An admin of one account isn't an admin of another.
- The last owner can't be removed or leave.
- Invitations: random token, tied to an email address, expiring, usable once.
- Removing someone must take effect at once. Rights stored in a JWT live until it expires, so read them from the database for important actions.
- Support staff acting as a customer: visible in the interface, limited in time, recorded with both names, and without access to passwords or payment.
- Record who did what to whom for changes of rights, deletions and exports.

## Test it as a table

Write the matrix with the user and turn it into tests:

| | Owner | Member | Other account | Not signed in |
|---|---|---|---|---|
| Read | 200 | 200 | 404 | 401 |
| Edit | 200 | 403 | 404 | 401 |
| Delete | 204 | 403 | 404 | 401 |

```ts
for (const route of allRoutes.filter(r => !PUBLIC.has(r.key)))
  it(`${route.key} refuses strangers`, async () => {
    expect((await call(route, { as: null })).status).toBe(401);
    expect([403, 404]).toContain((await call(route, { as: otherAccount, id: mine.id })).status);
  });
```

Creating `allRoutes` from the router means that new routes are included by themselves. After a refused change, check in the database that nothing happened.

## When reviewing

Search for every place that takes an id from outside (`params.id`, `req.body.*Id`, path parameters) and follow it to the query. Write down for each: route, check present or not, and where. Report confirmed holes with the exact request that shows them, tried against a local copy with two test accounts, never against other people's data. Fix by correcting the shared query, and then check whether logs show that someone already used it.
