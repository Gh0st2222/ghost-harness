---
name: code-review
description: Review a diff, branch or pull request for real defects, or check your own larger change before handing it over. Use when asked to review, audit or double-check code.
---

# Code review

A useful review finds the problems that would hurt someone, and says so clearly enough to act on. A long list of maybes buries them.

## Read

1. Learn what the change is meant to do from the request, pull request text or linked issue.
2. Read the whole diff: `git diff <base>...HEAD` for a branch, or `gh pr diff <number>`. For your own work include uncommitted and new files, which `git status` lists.
3. For each changed function, read the full function and its callers in the current code. Most real bugs sit where the change meets code the diff doesn't show.

## Look for

- **Wrong results:** inverted conditions, off-by-one, empty, null, zero, very large or non-ASCII input, wrong units, integer overflow, time zones.
- **Broken neighbors:** callers that relied on the old behavior, return value, order or error, plus saved data and config in the old format.
- **Failure paths:** errors swallowed or reported as success, partial writes, and files, handles or locks not released on an early return.
- **Timing:** shared state without protection, missing `await`, stale results arriving after newer ones, work on the UI thread.
- **Security:** outside input reaching a shell, SQL, HTML or file path; missing permission checks; secrets in code or logs.
- **Removed code:** for each deleted check or branch, what it protected and whether that still holds.
- **Missing pieces:** something the request asked for that isn't there, or a new test that would pass even without the change.

Raise style only where it breaks a rule the project has written down.

## Confirm each finding

Before you report one, trace it: with this input or state, this line does this, and the user sees that. Look for a guard elsewhere that already prevents it. Run it when that's cheap. If you can't build such a case, drop the finding. If it's plausible but you couldn't confirm it, include it and mark it as unconfirmed.

## Report

List findings with the most serious first. For each give the file and line, what goes wrong and when, and the suggested fix, in two or three sentences. Keep blocking problems apart from optional improvements.

If you found nothing serious, say so, along with what you checked and what you didn't. Don't invent minor points to fill the list.

A request to review is a request for findings. Change the code, or post comments on the pull request, only if the user asked for that too.

## Reviewing your own change

Read the diff as if somebody else wrote it. Look in particular for debug output, commented-out code, unrelated edits, formatting noise, forgotten callers, and any limit in the original request that the change breaks. Here you do fix what you find, then run the checks again.
