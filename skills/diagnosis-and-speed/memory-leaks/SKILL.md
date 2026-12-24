---
name: memory-leaks
description: Find why memory keeps growing in Node, browsers, Python, .NET, Rust or C++, and prove the fix. Use for out-of-memory errors and processes that grow until restarted.
---

# Memory that keeps growing

## Is it a leak?

Repeat the same action many times and record memory after each round, following a warm-up:

```powershell
1..30 | ForEach-Object { $p = Get-Process -Id $id; "{0,3}  private {1,7:n1} MB  handles {2}" -f $_, ($p.PrivateMemorySize64/1MB), $p.HandleCount; Start-Sleep 2 }
```

- Rises by about the same amount each round, without end: leak.
- Rises, then stays level: a cache, a pool or an allocator that keeps memory for later. Normal.
- Rises in steps and falls back: garbage collection. Look at the low points only.
- Level, but far too high: not a leak. Something loads too much at once.
- Handles rise too: files, threads or windows aren't closed. On Windows GDI and USER objects have their own limit of 10,000 per process, visible as columns in Task Manager. When it's reached, windows stop drawing.

Look at private bytes. The working set shrinks and grows as Windows decides. In managed runtimes compare the runtime's heap with private bytes: if only the latter grows, the leak is in native code or buffers outside the heap.

## Find what's kept

The method is the same everywhere: snapshot, run the action exactly 10 times, force a collection, snapshot, compare. Then look for types whose count rose by 10, or a multiple. The number tells you the culprit, where size alone doesn't.

**Browser:** DevTools, Memory, Heap snapshot. Click the bin icon before each. Take three snapshots, and in the third choose "Objects allocated between Snapshot 1 and Snapshot 2". Filter by `Detached` for removed DOM nodes still referenced. The Retainers panel shows who holds them. Read from the bottom up to the first name of your own.

**Node:** start with `--inspect` and use the same panel, or call `v8.writeHeapSnapshot()` twice. A snapshot needs about as much free memory as the heap has. If `process.memoryUsage()` shows `external` or `arrayBuffers` growing, it's `Buffer`s. A container that's killed while the heap looks small needs `--max-old-space-size` below the container's limit.

**Python:**

```python
import tracemalloc, gc
tracemalloc.start(15)
warm_up(); gc.collect(); a = tracemalloc.take_snapshot()
for _ in range(10): action()
gc.collect(); b = tracemalloc.take_snapshot()
for s in b.compare_to(a, "traceback")[:5]: print(s, *s.traceback.format(), sep="\n")
```

That shows where it was allocated. For who holds it: `gc.get_referrers(obj)` or `objgraph.show_backrefs`. tracemalloc doesn't see C extensions.

**.NET:** `dotnet-counters monitor -p N` for the trend, `dotnet-gcdump collect -p N` twice, and compare in Visual Studio or PerfView. For native handles take a full dump.

**Go:** `go tool pprof -base heap1.pb.gz heap2.pb.gz`, view `inuse_space`. Mostly it's goroutines: compare `/debug/pprof/goroutine?debug=1`, and since 1.27 `/debug/pprof/goroutineleak`.

**C, C++:** AddressSanitizer finds leaks at exit on Linux. On Windows its leak detection isn't available, so use the CRT debug heap: `_CrtSetDbgFlag(_CRTDBG_ALLOC_MEM_DF | _CRTDBG_LEAK_CHECK_DF)`, or the heap profile in Visual Studio.

**Rust:** cycles of `Rc` or `Arc`, `Box::leak`, `mem::forget`, and unbounded channels. `dhat` shows what's alive at the end.

## Usual suspects

| Cause | Fix |
|---|---|
| Event listener, subscription, observer or timer added per use and never removed | Remove it in the cleanup. In the browser pass `{ signal }` to `addEventListener` and abort once for all |
| A map used as a cache with no limit | A maximum size, or `WeakMap` if the key is an object with its own lifetime |
| A closure that keeps a large object because it uses one field | Copy the field out first |
| Static or global lists: logs, history, metrics per user id | A bound. Never put ids into metric labels |
| Unbounded queue: the producer is faster than the consumer | Limit it, and let the producer wait |
| Tasks or goroutines waiting forever | Timeout or cancellation |
| .NET: `+=` on an event of a long-lived object | `-=`, or a weak event. The publisher holds the subscriber |
| .NET: `IDisposable` without `using`, `DbContext` that lives too long | Shorter scope |
| Python: `lru_cache` on methods, exceptions stored with their traceback | See who holds `self` |
| Object URLs, canvases, WebGL textures, `ImageBitmap` | `URL.revokeObjectURL`, `.close()`, `dispose()` |
| Parent and child with strong references both ways | One side weak |

`MaxListenersExceededWarning` in Node is almost always the first row. Raising the limit hides it.

## Fragmentation and allocators

If the runtime's own heap is flat while private bytes rise, and no handles grow: many buffers of varying size can fragment the heap. In Python, freed memory often isn't returned to the system. Process large batches in a child process that ends. In .NET arrays above 85,000 bytes go to the large object heap, so rent them from `ArrayPool<T>`.

## Prove the fix

Run the same rounds as at the beginning, at least 50, and show the curve before and after: "+2.1 MB per opened document before, level within 1 MB over 100 documents now". Then test the case you may have broken: a listener removed too early, or a cache that now misses.

A test that keeps it fixed: run the action 100 times, collect, and assert that the number of live instances is back to the start (`WeakRef`, `weakref`, `WeakReference`). Don't assert on megabytes, which are too noisy.
