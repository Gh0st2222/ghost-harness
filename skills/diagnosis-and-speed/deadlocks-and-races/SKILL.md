---
name: deadlocks-and-races
description: Find why a program hangs, freezes or gives different results by timing, using stack dumps and race detectors. Use for hangs, deadlocks, data races and frozen windows.
---

# Hangs, deadlocks and races

## It hangs: take the stacks before killing it

A hung process contains the answer. Take two dumps a few seconds apart.

| Program | Stacks of all threads |
|---|---|
| Python | `py-spy dump --pid N`, with `--locals` for variables. In code: `faulthandler.dump_traceback_later(30)` |
| .NET | `dotnet-stack report -p N` |
| Java | `jcmd N Thread.print`, which names deadlocks |
| Go | `/debug/pprof/goroutine?debug=2`, or `dlv attach N` and then `goroutines -t`. `kill -QUIT` works on Linux and macOS only: on Windows Ctrl+Break ends the program without stacks |
| Native on Windows | Task Manager, Details, "Create memory dump file", then `~*k` in WinDbg |
| Node | Start with `--inspect`, or attach later with `node inspect -p N`, and press pause |
| Rust, Tokio | `tokio-console`, since native stacks show only idle workers |

CPU use tells you which kind it is:

- **0%, stacks unchanged:** waiting for a lock, for input, or for a message that never comes.
- **100% of a core:** an endless loop, or a retry without a pause.
- **0%, and only the window is frozen:** the UI thread is blocked. Look at the main thread's stack.

In a deadlock, write down for each thread what it holds and what it wants. A circle in that list is the proof.

## Common causes of hangs

- **Two locks in different order.** Define one order for the whole program and keep it. Better, hold only one at a time: copy what you need, release, continue.
- **Calling foreign code under a lock:** callbacks, events, logging, `Dispose`. That code takes another lock or comes back to yours. Collect the callbacks under the lock and call them afterwards.
- **Blocking on async code:** `.Result` or `.Wait()` in a C# UI, `block_on` within an async runtime. The continuation needs the thread that's waiting.
- **UI thread waits for a worker, and the worker sends a message to the UI** (`SendMessage`, `Invoke`). Use `PostMessage` or `BeginInvoke`.
- **Child process with full pipes:** the parent waits for the exit, while the child waits for someone to read its output. Read stdout and stderr both, at the same time (`communicate()`, `output()`), or send them to a file. The program works in tests and hangs as soon as output exceeds a few kilobytes.
- **Child waits for input:** `git` asking for a password. Close its standard input, and set `GIT_TERMINAL_PROMPT=0`.
- **Pool exhausted:** each of ten workers holds a connection and wants a second one. The same with thread pools, where tasks wait for tasks in the same pool.
- **Lost wake-up:** waiting on a condition without checking it in a loop, or signalling before the other side waits.
- **A lock that isn't released** after an exception or early return. Use `with`, `lock`, `defer`, guards.
- **Non-reentrant locks** taken twice by the same thread: Rust and Go mutexes, `SemaphoreSlim`, Python's `Lock`.

A timeout on the lock turns a hang into an error with a stack. That's good for diagnosis but isn't a fix.

## It's wrong sometimes: a race

Use a detector where there is one, since reading the code seldom finds it:

- Go: `go test -race`, or a race build under realistic load
- C, C++, Rust: ThreadSanitizer, on Linux or macOS (`-fsanitize=thread`; Rust: nightly with `-Zsanitizer=thread`). It isn't available with MSVC. For Rust also `loom` for small lock-free parts
- .NET, Python, JavaScript: none in general use. Work with the list below

A detector reports only what happened in that run. Every report is real, even if "it always works".

Patterns to look for when reading:

1. **Check, then act:** `if not exists: create`, `if (cache[k] == null) cache[k] = ...`, `if stock > 0: stock -= 1`. Make it one step: `O_EXCL`, `CreateNew`, `GetOrAdd`, `UPDATE ... WHERE stock > 0`, a unique constraint.
2. **Read, change, write:** `count++` from several threads, or around an `await`. Atomics, a lock, or one owner.
3. **Published too early:** a thread started in a constructor, or a flag set before the data.
4. **A collection read while another thread changes it.** Copy under the lock and iterate over the copy.
5. **Late answers:** in interfaces, request 1 answers after request 2. Compare a request number, or cancel the older one.
6. **A flag without synchronisation** to stop a thread. In optimised builds the loop may never see it. Use an atomic or a cancellation token.
7. **Two instances of the program,** or a job that starts while the last is still running. Use a lock file, a named mutex or a database lock.

`await` doesn't protect. Everything can change between the line before and the line after it, in one thread too.

## Make it happen on demand

Widen the window: put a sleep of 100 ms at the place you suspect, between check and act. If the failure becomes regular, the explanation holds. This works better than running it a thousand times. Or let the two sides stop at barriers and release them in the bad order. That becomes the regression test.

Logging changes the timing and can hide the bug. Write events with thread id and a high-resolution time into a memory buffer, and print it after the failure.

## Fix

In this order: remove the sharing (each task its own data, one owner reached by messages); make the data immutable and replace it as a whole; one lock around the complete invariant, with a comment saying what it protects; atomics for a single counter or flag. `volatile` in C++ and C# isn't a lock. `Sleep`, retries and "just catch the exception" make it rarer and harder to find.

Taking the lock in one more place isn't enough if any other access goes without. Search for every use of the variable.

## Check

The provoked failure from above must be gone with the delay still in place. Then remove the delay, run under load with more threads than cores, and use the detector again. Report the exact sequence that led to the fault, step by step with threads A and B, so that the reader can check the reasoning.
