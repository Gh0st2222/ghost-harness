---
name: debugging
description: Find the real cause of a bug, crash, failing test, flaky behavior or slowdown before changing code. Use when something is broken or behaving oddly and the cause isn't obvious from the error message.
---

# Debugging

A fix made without knowing the cause usually moves the bug somewhere else. The aim is to be able to say "this happens because X, and here is what shows it" before editing the code.

## 1. Make it happen

Get the failure on demand with the shortest command or script you can. You need it twice: to test your explanation, and to prove the fix. If you can't reproduce it, say so, then collect evidence from logs, versions, inputs and environment. Don't present a guess as a fix.

Read the whole error. The first error in the output matters most, since later ones are often its consequences. In a stack trace, start at the deepest frame that belongs to the project.

## 2. Narrow it down

Cut the search space in half with each step:

- **It used to work:** `git log` on the file, or `git bisect` when you have a quick test. A bisect moves the checkout, so do it in a separate worktree if there are uncommitted changes.
- **It works for some inputs:** compare a working case and a failing one, and remove differences until one is left.
- **It crosses several parts:** log the value at each boundary. The bug is between the last correct value and the first wrong one.
- **It works on one machine only:** compare versions, environment variables, paths, line endings, locale and permissions.

Check that you're running the code you're editing. Stale builds, caches, a second installed copy and an old process still running account for many "my fix does nothing" cases. A temporary, obvious log line settles it.

## 3. Test the explanation

Write one sentence: "I think X, because Y. If so, doing Z should show W." Then do Z.

Change one thing at a time. If the result isn't W, the explanation is wrong, even if it was attractive. Undo that experiment before the next one, so leftovers from failed attempts don't pile up in the code.

It helps to look at actual values early. Reasoning about what a variable should contain takes longer than printing it.

## 4. Fix and confirm

- Fix the place where things first go wrong. Catching the exception, adding a delay or adding a null check downstream only hides the symptom, unless that really is where the case belongs.
- Search for the same mistake elsewhere in the code. Fix it where it's the same bug, and mention it where it's only similar.
- Run the reproduction again, then the nearby tests. Add a regression test if the project has tests, and see it fail without the fix.
- Remove your logging and experiments, and read the final diff to be sure.

## Particular kinds of bug

**Flaky:** run it many times and count failures before and after, because one pass proves nothing. Look for shared state, test order, real clocks, unawaited async work, and threads reading what another is writing. Wait for a condition instead of sleeping longer.

**Slow:** measure first, with a profiler or timers around the stages. Improve the largest part, and give the before and after numbers from the same setup.

**Visual:** capture the wrong state and look at it, then inspect computed sizes, positions and colors. Check what paints last and what clips it. On native Windows apps, also check DPI scaling, client versus non-client area, and whether the window repaints after the change.

**Hangs:** find what it's waiting for with a stack dump, or with logs before and after each blocking call.

## Report

Say what the cause was, how you know, what you changed, and how you confirmed it. If the evidence points to a cause but doesn't prove it, say that.
