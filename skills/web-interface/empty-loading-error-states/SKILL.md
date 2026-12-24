---
name: empty-loading-error-states
description: Design what a screen shows with no data, while loading, offline, on failure or without access. Use for spinners, skeletons, empty lists, error pages and toasts.
---

# Screens without the expected content

## List the states first

For each view that shows data, decide what's visible in each case. One value describes the state, not several booleans:

```ts
type View<T> =
  | { kind: "loading" }
  | { kind: "ready"; data: T; refreshing?: boolean; stale?: boolean }
  | { kind: "empty"; reason: "new" | "filtered" | "done" }
  | { kind: "error"; error: AppError; previous?: T }
  | { kind: "denied" };
```

The most frequent mistake is showing "No entries" while loading, or when the request failed. An empty list from an error looks to users like lost data. Check in this order: error, loading, denied, empty, ready.

## Loading

| Duration | Show |
|---|---|
| under 200 ms | Nothing. A flicker is worse |
| 0.2 to 1 s | A quiet sign at the place that changes |
| 1 to 10 s | Skeleton or spinner with words: "Loading invoices…" |
| over 10 s | Progress with numbers, a way to cancel, and permission to leave: "You can close this page. We'll email you" |

```css
.spinner { animation: spin 1s linear infinite, appear 0s 250ms both; }
@keyframes appear { from { visibility: hidden; } }
```

This delay needs no script. If the spinner is shown, keep it for at least 400 ms.

- **Skeletons** only if they have the shape of what comes, with the same heights, so nothing jumps. For unknown content a spinner is more honest. A whole page made of pulsing bars isn't progress.
- **Show old data while new data loads,** slightly dimmed. Clear it only if it belongs to something else, for example another customer. Then clear it at once.
- One sign per area, not seven spinners. Whatever is ready appears, and the important part first.
- Buttons keep their width and show "Saving…". Don't cover the whole page.
- Progress bars never go backwards, and don't wait at 99%. If you don't know the share, show steps: "2 of 4: checking addresses".
- For screen readers: `aria-busy="true"` on the area, and one message in a `role="status"`.

## Empty

Three different cases with different texts:

1. **New:** nothing there yet. Say what will appear here, what it's good for, and offer the first step: "No projects yet. A project collects drawings and notes for one site. [Create project] [Open the example]". An example with sample data often helps more than text.
2. **Filtered:** "No invoices from March over 5,000 €." with "Clear filters". Never the button "Create your first invoice" when there are 300.
3. **Done:** "All answered." No action needed. A little joy is allowed.

Keep the frame: heading, filters, table header. No illustration that fills the screen. In small areas one grey sentence is enough. If the user may not create anything, say who can.

## Errors

Every message answers: what happened, what about my work, what can I do?

> **The report couldn't be saved.** The connection was lost. Your changes are still here. [Try again]

Not: "Oops! Something went wrong", "Error 500", "Invalid input", or a stack trace.

| Cause | Say and offer |
|---|---|
| Offline | "You're offline. We'll save as soon as you're connected again." |
| Timeout, 502, 503 | "The server isn't answering." Try again |
| 401 | Sign in, then return to the same place with the entries kept |
| 403 | What's missing, and who can grant it. Name the signed-in account, since it's often the wrong one |
| 404 | "This project was deleted or never existed", search, back to the list |
| 409 | "Ana changed this at 14:02." Show the difference |
| 422 | At the field, not on top |
| 429 | When it's possible again |
| 500 | It's our fault, not yours. Reference number to copy, contact |

- **Where:** as close as possible to the cause. One failed widget doesn't take the page away. For the whole page only if nothing works without it.
- **Try again** repeats exactly this step. Reloading the page is no solution, as it destroys entries. Safe reading may be repeated automatically two or three times before anything is shown.
- Technical details go into the log with the same reference number.
- Never blame: "Enter a date after 3 May", not "You entered an invalid date".
- Say only what you know. "Check your connection" is annoying when the server is down. `navigator.onLine === false` is reliable, `true` says little.
- For a serious failure, the page with the message must not depend on the thing that failed: static, without fonts from elsewhere, without a database.

## Short messages (toasts)

Only for confirmations of something that happened elsewhere or can be undone: "Moved to archive. [Undo]". Not for errors, which must stay until they're dealt with, and not for anything visible anyway.

- 5 seconds plus time for reading, stops on hover and focus. With an action 10 seconds, and the same action available in another place too.
- One at a time. Combine: "3 files moved".
- `role="status"`. In a place that covers no buttons, and in front of an open dialog (`popover="manual"`).

## Optimistic changes

Show the result at once when it nearly always succeeds and is easily undone: like, tick, rename, sort. Not for payment, sending and deleting for good. If it fails, put it back *and* say so, at the element itself. Several quick changes: send in order, and don't let an old answer overwrite a newer state.

## Offline and slow

Show what's stored, with its age: "As of 14:02". Mark unsent changes at the entry. Limit every request in time (10 to 15 seconds), or the spinner turns for ever. Lost the connection for a live view? Say it in the view, since silent old numbers are dangerous.

## Check

Force every state and take a picture. In Playwright:

```ts
await page.route("**/api/invoices*", r => r.fulfill({ json: [] }));            // empty
await page.route("**/api/invoices*", r => r.fulfill({ status: 500 }));         // error
await page.route("**/api/invoices*", async r => { await new Promise(f => setTimeout(f, 3000)); await r.continue(); });
await page.route("**/api/invoices*", r => r.abort());                          // connection lost
```

- Look at each picture as if you knew nothing. Is it clear what happened and what to do?
- With an answer after 100 ms nothing flickers. With 3 seconds nothing jumps when the content arrives.
- Fail while saving, then try again: the entries are there, and only one record exists.
- Sign out in a second tab and continue in the first.
