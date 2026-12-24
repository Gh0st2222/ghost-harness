---
name: mocks-and-fakes
description: Decide what to replace in a test and how - HTTP, clock, files, services. Use when tests need mocks, break on every refactor, or pass while the real thing fails.
---

# What to replace in a test, and how

Replace what you don't control or can't afford: other companies' services, time, randomness, sending mail, payment. Use the real thing for your own code, plain libraries, the file system (in a temporary folder) and usually the database.

A test that mocks the project's own modules checks that the code is written the way it's written. It breaks when you restructure and stays green when two modules no longer fit together. That's the most frequent fault in generated tests.

## Choose the kind

| Need | Use |
|---|---|
| A dependency must answer something | Stub: fixed answer |
| It has behaviour over several calls (store, then read) | Fake: a small working version in memory |
| What matters is that something was sent | Recorder: a list of messages, checked at the end |
| Exact calls in exact order are the requirement | Mock with expectations. Rare |

Prefer a fake to many stubs. A `FakeMailer` with `sent: Message[]`, used by all tests, is easier to read and to change than `mockReturnValueOnce` in forty places.

## Replace at the edge

**HTTP:** intercept the request, not the function that makes it. Then the URL, headers, parsing and error handling are tested as well.

- JavaScript: `msw` (3 is ESM-only and needs Node 22):

```ts
const server = setupServer(http.get("https://api.example.com/rates", () => HttpResponse.json({ EUR: 1.08 })));
beforeAll(() => server.listen({ onUnhandledRequest: "error" }));
afterEach(() => server.resetHandlers());
afterAll(() => server.close());
```

- Python: `respx` for httpx, `responses` for requests
- .NET: a custom `HttpMessageHandler`. Go: `httptest.NewServer`. Rust: `wiremock`

Take the response body from a real answer, with personal data removed, and not from memory. Also test 500, a timeout, an empty list and broken JSON.

**Time:** pass a clock in, or use the runner's fake timers. In Vitest: `vi.useFakeTimers()`, `vi.setSystemTime("2026-05-01T10:00:00Z")`, `await vi.advanceTimersByTimeAsync(5000)`, and `vi.useRealTimers()` at the end. If a test hangs with fake timers, something real waits for a timer. Fake only what you need: `{ toFake: ["Date"] }`. .NET has `FakeTimeProvider`, Go `testing/synctest`, Tokio `tokio::time::pause`.

**Randomness:** a seed or a generator as parameter.

**Services you've wrapped:** write a thin class of your own around the vendor's SDK and replace that. Don't mock types you don't own, since you'd be guessing how they behave.

## Traps

**Patching the wrong place (Python).** `from mailer import send` in `orders.py` copies the name. Patch `"orders.send"`, not `"mailer.send"`. Always use `autospec=True`, or a mock accepts wrong arguments and misspelled names: `mock.asert_called_once()` used to pass silently.

**Hoisting (Vitest, Jest).** `vi.mock("./mail")` is moved above the imports, so it can't use variables from the file. Create them with `vi.hoisted(() => ...)`. To replace one export only: `vi.mock(import("./mail"), async (importOriginal) => ({ ...(await importOriginal()), send: vi.fn() }))`. A function called within the same module isn't affected by the mock.

**Leaking.** Set `restoreMocks: true` in the config, or use fixtures (`monkeypatch`, `mocker`) that undo themselves. Vitest 5 clears the recorded calls before each test by default, older versions don't. Clearing keeps the replaced implementation, restoring brings back the original.

**A mock that can't fail.** The real service rejects an empty list, and the stub accepts it. For each replaced service keep one contract test against the real one (or its sandbox), run daily or by hand, which sends the same requests and compares the shape of the answers.

**Mocks returning mocks.** `user.getAccount().getPlan().getLimit()` as three nested stubs shows that the function should receive the limit.

**The spy that calls the real thing.** `vi.spyOn(fs, "rm")` still deletes, unless you add `.mockImplementation(...)`.

## Assertions

Check the result first. Check a call only when the call *is* the result: the mail sent, the charge requested, the event published. Then check the content that matters:

```ts
expect(mailer.sent).toEqual([expect.objectContaining({ to: "ana@example.com", template: "receipt" })]);
```

Not `toHaveBeenCalled()`, which is satisfied by a wrong recipient. For "didn't happen", check an empty list after the work has finished.

## Decide between two designs

If a test needs more than three replacements, the function does too much. Separate the decision from the doing: `decideReminders(users, now)` returns a list and needs no replacement, and a short function that sends the list is covered by one test with a fake.

## Check

- Rename an internal function or merge two private ones. No test should break.
- Change the real contract, for example a field name in the vendor's answer, in the fixture. A test should break.
- Remove the line that calls the service. The test that claims to cover it must fail.
- Turn off the network and run the suite.
