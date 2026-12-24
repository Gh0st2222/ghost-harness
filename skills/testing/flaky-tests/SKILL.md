---
name: flaky-tests
description: Find why a test passes and fails at random, measure the rate, fix the cause and prove it. Use for intermittent CI failures, or tests that pass alone and fail together.
---

# Flaky tests

A flaky test reports a real race, either in the test or in the product. Find out which before changing anything. A longer timeout or a retry hides both.

## Measure first

Count failures in many runs. Without a number you can't tell whether a fix worked.

```powershell
npx vitest run path/to.test.ts --repeats 100
npx playwright test path/to.spec.ts --repeat-each 50 --retries 0
go test -run TestName -count=200 ./pkg
$fail = 0; 1..50 | ForEach-Object { python -m pytest -q path/test_x.py::test_y *> $null; if ($LASTEXITCODE) { $fail++ } }; "$fail of 50"
```

If it failed in `f` of `n` runs, you need about `3 * n / f` runs in a row without a failure to be 95% sure that it's fixed. A test that fails 1 time in 20 needs 60 clean runs, not 5.

If it never fails locally, make the machine more like CI: fewer cores (`--workers=2`, or processor affinity with `start /affinity 1`), other work in parallel, the whole suite instead of one file, the same order and seed as the failed run, UTC, and a clean checkout.

## Read the pattern

| Pattern | Look for |
|---|---|
| Passes alone, fails in the suite | State left by another test: globals, module cache, mocks not restored, database rows, environment variables, files |
| Fails alone, passes in the suite | It depends on something an earlier test prepared |
| Fails only in parallel | Shared port, file name, database, user account |
| Fails under load or on CI | Fixed waits, short timeouts, assumptions about order |
| Fails at certain hours or dates | Time zone, midnight, end of month, clock change, expired certificate or token in a fixture |
| Different value each time | Unordered results: SQL without `ORDER BY`, hash maps, parallel work, random data without a printed seed |
| Fails once, then never | First start: downloads, migrations, cold caches |

For state left by another test, find the culprit by halving: run the first half of the files plus the failing one, keep the half that still fails, repeat. Use a fixed order: `pytest -p no:randomly`, or `--randomly-seed=1234` with the seed from the log, and for Vitest `--sequence.shuffle --sequence.seed=1234`.

## Fix the cause

**Waiting.** Replace each sleep by waiting for the condition itself, with a generous limit: `await expect(locator).toHaveText("Saved")`, `vi.waitFor(() => expect(...))`, or an event or promise from the code. A long limit costs nothing when the test passes. If there's nothing to wait for, the product gives no sign that it's finished, and users have the same problem.

To check that something does *not* happen, a pause is no proof. Trigger something that comes after it, wait for that, and then check.

**Time.** Inject a clock or use fake timers. Advance them with the async versions (`vi.advanceTimersByTimeAsync`), or promises between the timers don't run. Never compare with `now()` computed a second time.

**Shared things.** Port 0, so that the system chooses. A temporary folder per test. Unique names per test. A database or transaction per worker. Restore mocks automatically (`restoreMocks: true`), and reset what the test changed in a teardown that also runs after a failure.

**Order.** Add `ORDER BY` if the order matters to users, otherwise compare as sets.

**Unfinished work.** A promise that nobody awaited finishes during the next test, and the error is reported there. Look for calls without `await` in the test *before* the failing one. `vitest --detect-async-leaks` helps.

**Random data.** Print the seed on failure, and run with it. Often it's found a real bug.

**The product is wrong.** A double click that submits twice, a button that's active before the handler is attached, a late response that overwrites a newer one: fix the product and keep the test.

## If you can't fix it now

Take it out of the blocking run with a reason and a ticket (`test.fixme`, `@pytest.mark.skip(reason=...)`), and say so. A quarantined test protects nothing, so note what's uncovered.

Automatic retries are acceptable for browser tests on CI, at most 1 or 2, if the flaky ones are reported. Playwright marks them as "flaky", and `--fail-on-flaky-tests` keeps them from being ignored. Don't add retries to unit tests.

## Prove it

Reproduce the failure on demand before the fix, if possible by provoking it: add a delay of 200 ms at the suspected place in the code. If the failure becomes certain, the explanation is right. After the fix the test must pass with that same delay. This is stronger than any number of repeated runs. Then remove the delay, and run the number of repetitions calculated above.

Report the cause, whether test or product was at fault, and the rates: "7 of 100 before, 0 of 300 after".
