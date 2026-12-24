---
name: tests-for-existing-code
description: Add a first useful test suite to a project or module that has none. Use when asked to add tests or coverage to old code. To restructure the code itself, use refactor-untested-code.
---

# A first test suite for code without tests

"Add tests" to a whole project can go on forever. Agree on a size, or choose one: the first round is a runner that works, one test of the most important path from outside, and tests for the two or three riskiest units. Not a file of trivial tests for every module.

## 1. Get one test running

Look for leftovers first: a `tests` folder, a runner in the dependencies, a CI step. Use those.

If there's nothing, take the standard of the ecosystem: Vitest for Vite projects, `node --test` for a small Node package, pytest, `cargo test`, `go test`, xUnit for .NET. Add only the runner. Write one real test, get it green, make it fail, and record the command in the README and, if there's CI, in the workflow. Everything after that is easier.

If importing a module connects to a database, reads the environment or starts a server, that's the first thing to fix: move start-up into a `main` function, so that tests can import the rest.

## 2. Choose what to test first

Rank by damage times likelihood:

- **Damage:** money, data loss, permissions, what every user goes through
- **Likelihood:** changed often and fixed often. Git knows:

```powershell
git log --since="1 year ago" --format= --name-only | Group-Object | Sort-Object Count -Descending | Select-Object -First 20 Count, Name
git log --since="1 year ago" --oneline -i --grep="fix" --name-only --format= | Group-Object | Sort-Object Count -Descending | Select-Object -First 10 Count, Name
```

Files at the top of both lists come first. Stable old code that nobody touches comes last, however ugly it is.

## 3. Begin from the outside

One test through the front door covers more than fifty small ones, and doesn't depend on the internal structure:

- web service: start the app in process, send a request, check response and database
- command line tool: run it with a sample file, compare output and exit code
- library: the example from the README
- web page: open it, do the main task, check the result

Then go inward to units with complicated rules, where many cases are needed.

## 4. Find out what "right" is

Without a specification, the code only tells you what it does. Look at the README, comments, tickets, commit messages, the interface and the callers. Then sort each surprising result:

- clearly intended: write a test for it
- clearly a bug: don't lock it in. Report it, and add a test marked as an expected failure (`it.fails`, `@pytest.mark.xfail(strict=True)`) if the user doesn't want the fix now
- unclear: write the test for the current behaviour with a comment that says so, and ask

Never adjust an assertion until it's green without deciding which of these it is.

## 5. Get at code that resists

| Obstacle | Smallest way in |
|---|---|
| Calls the clock, random numbers, environment | Optional parameter with the real one as default |
| Creates its own client inside | Accept it as an optional argument |
| Calculation in the middle of input and output | Extract the calculation |
| Global state | Reset it in a fixture. Note it as debt |
| Private function with rules | Test through the public one. If that needs 30 lines of setup, the function wants a module of its own |
| Sends mail, charges cards | Replace at the network edge |
| User interface with logic in event handlers | Extract the handler's decision |

Change production code only that far. Bigger restructuring needs the tests you're about to write.

## 6. Keep it pleasant

- The whole suite under a minute at first, or people stop running it. Mark slow ones and run them separately.
- One helper that builds a valid object with overrides, so that tests don't break when a field is added.
- No network. Block it, so that a forgotten mock fails instead of calling a real service: `pytest-socket`, `msw` with `onUnhandledRequest: "error"`, `nock.disableNetConnect()`.
- Tests must pass in any order and alone. Check it from the beginning with random order (`pytest-randomly`, `vitest --sequence.shuffle`), because it's hard to add later.

Set no coverage target for the whole project. If the user wants a rule, use one for changed lines only, or "must not fall".

## Report

What is protected now, in terms of behaviour, not files. The command, the number of tests and the time they take. The bugs found on the way, with inputs that show them. And the next three things you'd test, in order.
