---
name: test-cases-for-a-change
description: Choose which cases to test, at which level, for a new feature or bug fix, and prove the tests can fail. Use when asked to write tests for something just built or fixed.
---

# Choosing test cases for a change

A useful suite for one change is usually 4 to 12 tests, not 40. Each test must be able to fail for a reason that none of the others covers.

## List what could be wrong

Look at the change and write one line for each way it could be broken. Go through these sources:

1. **The request.** Every sentence that promises something is a case.
2. **Each branch you added:** which input takes it, and which nearly does?
3. **Borders:** for a limit of 10, test 10 and 11. 5 and 50 add nothing.
4. **Special values** that this code can really receive: empty, one, many, duplicate, null, zero, negative, very long, non-ASCII.
5. **State:** called twice, in the other order, after a failure, for something already done or deleted.
6. **Failure of what it depends on:** timeout, rejection, a partial result.
7. **Who:** another user, no permission.
8. **What must not change:** the neighbour that shares the code you edited.

Cross out what the type system rules out, what an existing test covers, and what only tests the framework.

For a bug: first write the test that reproduces it as the user saw it, and see it fail with the reported symptom. Then fix. Then add one more for the sibling case, because the same mistake usually exists on the other side of the border.

## Choose the level

Take the lowest level at which the thing could really be broken.

| What can go wrong | Level |
|---|---|
| Calculation, parsing, rules, state changes | Plain function test. Many cases, milliseconds |
| Query, mapping, constraint, transaction | Test with a real database |
| Route, status code, validation, permission, JSON shape | Call the app through its HTTP layer, in process |
| Component shows or hides something, form behaviour | Component test by role and text |
| Several pages, sign-in, payment, file upload | One browser test for the main path |
| Look | Screenshot |

If the logic sits inside a handler or component and is hard to reach, pull it out into a function and test that. Don't write ten browser tests for ten rules.

## Write each one

- The name says the rule: `rejects a transfer above the daily limit`. Not `test transfer 2` or `works correctly`.
- One behaviour per test. Several assertions about the same result are fine.
- Show the values that matter in the test itself, and hide the rest behind a helper.
- Write the expected value by hand. `expect(total).toBe(items.reduce(...))` repeats the code and its bug.
- Assert the outcome, not the way: the returned value, the stored row, the visible text. Not "calls `calculate` once".
- Compare the whole result where practical. `toContain("error")` passes for the wrong error.
- For errors check type or code, and that nothing was changed.
- Use a table for many inputs of one rule: `it.each`, `@pytest.mark.parametrize`, `[Theory]`, a slice of cases in Go.

Follow the project: same folder, same runner, same helpers, same naming. Read two neighbouring test files before you write.

## Tests that can't fail

These are the typical defects of generated tests:

- An async assertion without `await`: with Jest, `expect(promise).rejects.toThrow()` finishes before it's checked. Vitest 5 fails such a test, older versions only warn.
- A `try/catch` in the test with the assertion in the `catch`: nothing thrown, test green.
- Everything is mocked, and the test compares the mock's return value with itself.
- An assertion inside a loop over a list that happens to be empty.
- `toBeTruthy()` or `toBeDefined()` on something that always is.
- The expected value was copied from the output without checking that it's right.

So prove each one: break the code on purpose (flip the condition, remove the new line, return early), run, and see the right test fail with an understandable message. Then restore it. For many tests do this with three or four different breaks, and note which test caught each. If a break is caught by none, a case is missing. If a test never fails, delete it.

A tool does the same at scale, if the project has one: Stryker for JavaScript and C#, `mutmut` for Python, `cargo mutants` for Rust. Run it only on the changed files, as it's slow.

## Coverage

Use it to find lines you forgot, never as the goal. A line can be executed without anything being checked. 100% on the changed lines of business rules is reasonable, and tests for getters and generated code aren't.

## Report

Name the behaviours covered in plain words, the number of tests that ran, which deliberate breaks they caught, and what you left untested with the reason.
