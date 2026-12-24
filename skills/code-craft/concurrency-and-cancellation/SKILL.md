---
name: concurrency-and-cancellation
description: Write concurrent or async code with limits, timeouts, cancellation and clean shutdown. Use for parallel jobs, worker pools, queues or stoppable tasks. For an existing hang use deadlocks-and-races.
---

# Concurrent work that can be limited and stopped

Four questions must have an answer in the code before it's finished: how many at once, how long at most, who stops it, and what happens to the rest when one fails.

## Is concurrency needed?

- Waiting for network or disk: yes, with async or a few threads.
- Computing: only if one core is really the limit, and then with threads in Rust, Go, C# and C++, with processes in Python (unless you run a free-threaded build), and with worker threads in Node.
- A loop over 20 local items of a millisecond each: no.

## Set a limit

`Promise.all(items.map(fetchOne))` and `gather(*tasks)` start everything at once. With 5,000 items you exhaust sockets, get rate limited, or load everything into memory.

Defaults: 6 to 10 parallel requests to one host, the size of the connection pool for database work, the number of cores for computing. Raise it only while measured throughput still grows.

```ts
async function mapLimit<T, R>(items: T[], limit: number, signal: AbortSignal,
    fn: (item: T, signal: AbortSignal) => Promise<R>): Promise<R[]> {
  const results = new Array<R>(items.length);
  const failed = new AbortController();
  const both = AbortSignal.any([signal, failed.signal]);
  let next = 0;
  const worker = async () => {
    while (next < items.length) {
      both.throwIfAborted();
      const i = next++;
      results[i] = await fn(items[i], both);
    }
  };
  const workers = Array.from({ length: Math.min(limit, items.length) }, worker);
  try {
    await Promise.all(workers);
    return results;
  } catch (error) {
    failed.abort(error);
    await Promise.allSettled(workers);
    throw error;
  }
}
```

The `catch` part is what usually gets forgotten: `Promise.all` rejects on the first error, while the other calls keep running and writing.

Between a producer and a consumer use a queue with a maximum size, so that a fast producer waits. An unbounded queue only turns "too slow" into "out of memory".

## Give every task an owner

A task that's started and forgotten loses its errors and outlives its purpose. Start tasks inside something that waits for them and stops the siblings on failure:

| Language | Use |
|---|---|
| Python 3.11+ | `async with asyncio.TaskGroup() as tg`. `gather` doesn't cancel the others on error. `create_task` alone can be garbage collected midway, so keep a reference |
| Go | `errgroup.WithContext` with `g.SetLimit(n)` |
| Rust | `tokio::task::JoinSet`, which aborts its tasks when dropped. Dropping a plain `JoinHandle` lets the task run on |
| C# | `Parallel.ForEachAsync` with `MaxDegreeOfParallelism` and a token. `Task.WhenAll` waits for all and rethrows only the first error |
| JavaScript | the function above, or `p-limit` if it's there |

## Timeouts

Set one on every call that leaves the process. Many clients have none by default, `fetch` among them.

Use a deadline for the whole operation and pass on what's left of it. Three tries of 30 seconds under a user who waits 10 are pointless.

```ts
const signal = AbortSignal.any([userSignal, AbortSignal.timeout(10_000)]);
```
```python
async with asyncio.timeout(10):
    ...
```

A timeout tells you nothing about the other side. The payment may have gone through, so ask or repeat with the same idempotency key.

## Cancelling

Cancelling is a request that the work must notice. Pass the signal, token or context into every call that accepts one, and check it once per iteration in long computations. A cancel button that only hides the spinner is a bug.

- **Python:** cancellation arrives as `CancelledError` at an `await`. Clean up and raise it again. Code in `asyncio.to_thread` can't be cancelled and runs to its end.
- **Rust:** a future is cancelled by being dropped, at any `.await`. In `tokio::select!` the losing branch is dropped, so half-read data can vanish. `recv()` on a channel is safe there, `read_exact` and `write_all` aren't. Keep such a future outside the loop, pinned, or give it a task of its own.
- **C#:** pass the token on. `OperationCanceledException` is a normal ending, not an error to log.
- **Go:** every goroutine that sends on a channel needs `select` with `<-ctx.Done()`, or it hangs forever when the receiver has gone.
- **Child processes on Windows:** killing the parent doesn't kill its children. Use a job object with kill-on-close, `Process.Kill(entireProcessTree: true)`, or `taskkill /T /F /PID`.

Threads can't be killed safely in any of these languages. If the work can't be asked to stop, run it in a separate process.

In a user interface, starting a new search must abort the old one, and a result may only be shown if it belongs to the latest request. Otherwise a slow early answer overwrites a fast later one.

## Shutdown

1. Stop taking new work.
2. Let running work finish, with a limit such as 10 seconds. Containers get 10 seconds from Docker and 30 from Kubernetes before they're killed.
3. Cancel what remains, and wait for it.
4. Then close what the work used: queues, connection pools, log.

Closing the database first is the classic error. It produces a page of misleading errors at every deploy.

## Shared data

Prefer not to share: give each task its own input and collect results in one place. If you must, keep the lock short and never hold it across an `await` or a callback into foreign code. Even in single-threaded JavaScript, `const n = await read(); await write(n + 1)` loses updates when two run at once.

## Check

Test with a fake operation that records how many run at the same time, and assert the maximum. Then make item 3 of 10 fail, and see that nothing starts afterwards and nothing is still running when the call returns. Cancel midway, and check that it returns within a fraction of a second. Run it a hundred times, because one good pass shows little.
