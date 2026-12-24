---
name: cpu-profiling
description: Profile a slow program or function and speed up the part that matters. Use when code, a script or a server burns CPU or takes too long. For SQL use postgres-slow-queries, for pages slow-page-loads.
---

# Profiling a slow program

## Is it the CPU at all?

Compare CPU time with elapsed time before you open a profiler:

```powershell
$p = Start-Process .\app.exe -ArgumentList 'input.txt' -PassThru -NoNewWindow; $null = $p.Handle; $p.WaitForExit()
"elapsed {0:n2} s, cpu {1:n2} s" -f ($p.ExitTime - $p.StartTime).TotalSeconds, $p.TotalProcessorTime.TotalSeconds
```

- CPU about equal to elapsed: one core is busy. Profile it.
- CPU far below elapsed: it waits for disk, network, a lock or a child process. A CPU profile will show nothing useful. Log times around the outside calls, or sample stacks.
- CPU several times the elapsed: it's already parallel. Look for wasted work and lock contention.

## Prepare a fair measurement

- Use an optimised build with symbols. A debug build of Rust or C++ has other hot spots than the release. Rust: `[profile.release] debug = "line-tables-only"`. C++: `/O2 /Zi` with `/DEBUG` at link time.
- An input that takes 5 to 30 seconds, of the size users have.
- Run it five times and take the median. Laptops on battery and virus scanners change results by a factor of two.
- Separate start-up from the work.

## Tools

| Program | Command |
|---|---|
| Python | `py-spy record -o p.svg -- python app.py`, or `py-spy top --pid N` for a running one. From 3.15 without installing: `python -m profiling.sampling run app.py` |
| Python, by line | `kernprof -lv` (line_profiler), once you know the function |
| Node | `node --cpu-prof app.js`, then open the `.cpuprofile` in Chrome DevTools or speedscope.app |
| Browser | DevTools, Performance panel |
| Rust, C++, anything native on Windows | `samply record .\app.exe`, or Windows Performance Recorder (`wpr -start CPU`, `wpr -stop out.etl`, needs admin) |
| .NET | `dotnet-trace collect -- .\app.exe`, open in Visual Studio or convert with `--format speedscope` |
| Go | `go test -cpuprofile cpu.out -bench .`, or `net/http/pprof`; then `go tool pprof -http=: cpu.out` |

Avoid `cProfile` for the first look: it slows down small Python functions so much that it misleads. Sampling profilers don't have that problem.

## Read it

- **Total time** of a function includes what it calls, **self time** doesn't. Go down by total time from the top until it splits or a function with large self time appears.
- In a flame graph width is time and height is only depth. Look for wide flat tops.
- Look at call counts. A quick function called 40 million times is a problem of its caller.
- Garbage collection or allocation above about 10% means too many short-lived objects. The fix is where they're created.
- The largest possible gain is the part's share. Speeding up something that takes 8% of the time can save at most those 8%. Leave it.

## Fix in this order

1. **Don't do it.** Repeated calculation, results nobody uses, logging text that's built and thrown away, loading everything to show ten.
2. **Do it once.** Compile the regex, open the connection, read the file outside the loop.
3. **Better algorithm or structure.** Search in a list inside a loop becomes a set or dictionary. Nested loops over two lists become an index. Repeated sorting becomes a heap. Building strings with `+=` becomes a join. This is where factors of 10 to 1,000 are.
4. **Batches.** One query for 500 rows instead of 500 queries, buffered reading and writing.
5. **Lower the constant:** fewer allocations, arrays instead of maps, vectorised operations.
6. **Several cores,** only now. Eight cores give at most eight times and bring new bugs.

To confirm a suspected growth problem, run with n, 2n and 4n. Time that rises four times for each doubling is quadratic.

Change one thing, measure, keep it or undo it. A change that brings nothing is only added complexity.

## Traps

- Timing something once with cold caches, then again warm, and crediting the change.
- A micro-benchmark whose result isn't used: the optimiser removes the work. Use `std::hint::black_box`, BenchmarkDotNet, or `b.Loop()` in Go.
- Python: moving attribute lookups into local variables gives a few percent. Look for the algorithm first.
- JavaScript: the first thousand calls run unoptimised. Warm up, or use a benchmark tool.
- Console output on Windows is slow, so a program that prints much is measuring the terminal. Redirect it to a file.
- Real-time virus scanning can dominate programs that touch many small files. Compare in a folder that's excluded, if there is one. Don't change the user's settings for that.
- Improving the average while the slow cases stay slow. For servers look at the 95th and 99th percentile.

## Report

Give the command, input size, build type and median before and after: "import of 200,000 rows: 41.2 s to 3.8 s, median of 5 runs, release build". Name the cause in one sentence, and check that the output is identical, because a fast wrong result is easy to produce. If the project has benchmarks, add this case.
