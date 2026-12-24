---
name: error-handling-design
description: Decide which errors to raise, return, wrap, log or show, and what each message says. Use when errors are swallowed, vague, logged twice or shown raw to users.
---

# Deciding how errors are handled

Sort every failure into one of three kinds first. The rest follows from it.

| Kind | Examples | What to do |
|---|---|---|
| Expected answer | Not found, name taken, card declined, wrong password | Part of the return type. The caller must handle it. Not an error in the log |
| Outside trouble | Network down, disk full, file locked, timeout | Raise or return an error with context. Retry only where repeating is safe. Show the user what they can do |
| Bug | Null where impossible, index out of range, broken invariant | Don't catch it nearby. Let it reach the top, log the stack, fail this request or restart |

The usual mistake is to treat bugs as outside trouble: a broad `catch` returns an empty list, and the screen shows "No orders" while the query is broken. An empty result and a failed one must never look the same.

## Catch in few places

Catch only where you can do one of these: fix it, choose an alternative that the user would accept, add context, clean up, or report at the boundary. Everywhere else let it pass.

Boundaries are the request handler, the job runner, the command's `main`, the UI event handler, and each iteration of a loop over independent items. Every boundary needs exactly one handler that logs the full error and turns it into a response, exit code or message.

Log or pass on, never both. An error that is logged at each of five levels reads like five errors.

## Add context when you pass it on

Say what was being attempted and with which input, and keep the original as the cause:

```ts
throw new Error(`Import of ${file} failed at line ${line}`, { cause: err });
```
```python
raise ImportFailed(f"{file}, line {line}: {err}") from err
```
```go
return fmt.Errorf("import %s line %d: %w", file, line, err)
```
```rust
.with_context(|| format!("importing {}", file.display()))?   // anyhow
```
```csharp
throw new ImportException($"{file}, line {line}", ex);   // and "throw;" to pass on, since "throw ex;" resets the stack
```

One layer of context per boundary of meaning is enough. "failed to load: failed to read: failed to open" helps nobody.

## Types and codes

Create a separate type or code only when some caller will act differently on it. Callers decide by type or code, never by searching message text, which changes with versions and languages.

- Library or shared module: a small closed set, such as `NotFound`, `Conflict`, `Unavailable`.
- Application: one general error that carries a cause, plus the few kinds that become different responses.

## Traps by language

- **JavaScript:** a promise without `await` or `return` inside `try` escapes the `catch`. `catch (e)` can receive anything, so check `e instanceof Error`. `fetch` doesn't reject on 404 or 500: test `res.ok`. An error thrown in an event handler or timer isn't caught by the code that registered it.
- **Python:** `except Exception` is the widest you should write, since a bare `except` also swallows Ctrl+C. `asyncio.CancelledError` isn't an `Exception`, and after cleanup you must raise it again. `return` in `finally` discards the exception, and gives a `SyntaxWarning` since 3.14.
- **C#:** let `OperationCanceledException` pass before a general catch: `catch (Exception e) when (e is not OperationCanceledException)`. `async void` errors end the process.
- **Go:** a nil pointer of a concrete error type stored in an `error` isn't nil. Return a literal `nil`. Check the error of `Close` on files you wrote.
- **Rust:** `unwrap` is for tests and for invariants you can explain. Write the explanation: `expect("validated in parse()")`.
- **PowerShell:** cmdlets don't throw by default, and native programs only set `$LASTEXITCODE`.

## After the error

- **Clean up in every path** with `finally`, `using`, `with`, `defer` or `Drop`. Then look at what's half done: a written file, a reserved item, a disabled button, a spinner. Undo it or finish it.
- **Batches:** collect failures per item, continue, and end with "482 imported, 3 skipped" plus the three and why. Stop at once when the failures share a cause, such as a rejected login. A run in which every item failed must not exit with 0.
- **Fallbacks must be visible.** If the price service is down and you show a cached price, say how old it is and count it in the metrics. Otherwise you'll run on the fallback for months.
- **Start-up:** missing or invalid settings stop the program at once with the name of the setting. Don't limp on with a default that fails an hour later.

## What people read

Three parts: what didn't happen, why if known, and what to do now. In their words, with their data kept.

> Your changes weren't saved because the connection dropped. They're still here. Try again when you're back online.

Leave out codes and exception names, except a short reference id they can send to support. The log entry for that id holds the stack, the input ids and the version. Never write passwords, tokens or full personal records there.

For a command line tool: one line on standard error with the fix ("config.toml: unknown key 'prot' on line 4, did you mean 'port'?"), exit code 1 for failure and 2 for wrong usage, and the stack only with `--verbose`.

## Check

Cause each failure on purpose: stop the database, revoke the file permission, unplug the network, send broken input, throw inside a job. For each, see that the user learns something useful, the log has exactly one entry with the cause chain, nothing is left half done, and the exit or status code says failure. Then search the change for `catch` blocks that are empty or that return `null`, `[]` or `false`, and justify each one.
