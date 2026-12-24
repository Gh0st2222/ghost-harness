---
name: slow-builds
description: Measure and shorten build times for Cargo, TypeScript, Vite, MSVC, .NET and Gradle. Use when compiling, bundling or rebuilding after a small edit takes too long.
---

# Slow builds

## Which build is slow?

Measure three cases separately, since each has its own cures. Use `Measure-Command { ... }` and run each twice.

1. **Clean:** everything from nothing. Matters for CI.
2. **Nothing changed:** should take about a second. If it doesn't, something is rebuilt by mistake. Fix this first, because it's usually simple and helps all other cases.
3. **One small edit** in a file that's edited often. That's what developers feel. Optimise this one unless told otherwise.

Also check memory and disk during the build. A linker that swaps, or a virus scanner at the top of Task Manager, isn't solved by build settings.

## Rebuilds with no reason

Ask the tool why:

| Tool | Reason |
|---|---|
| Cargo | `$env:CARGO_LOG='cargo::core::compiler::fingerprint=info'; cargo build`, and search for `dirty` or `stale` |
| MSBuild, .NET | `dotnet build -v:d` and search for "Building target … completely", or `-bl` and open the log in the MSBuild Structured Log Viewer |
| Ninja, CMake | `ninja -d explain` |
| Gradle | `gradlew build --info`, look for "is not up-to-date because" |
| Turborepo | `turbo run build --summarize`, and compare the inputs of two runs |

Typical culprits: a generated file with the current time in it, a `build.rs` without `cargo::rerun-if-changed`, different flags or features in editor and terminal so that they throw away each other's results, a step without declared outputs, and a version number or git hash compiled into a base library.

## Cargo

```powershell
cargo build --timings          # writes a chart to target\cargo-timings
```

- Long bars at the end, alone: one large crate everything waits for. Split it, or move code that changes often out of it.
- Edit loop: on Windows the linker is the largest part. Use `rust-lld`, in `.cargo/config.toml`: `[target.x86_64-pc-windows-msvc] linker = "rust-lld.exe"`. Reduce debug info: `[profile.dev] debug = "line-tables-only"`, and `[profile.dev.package."*"] debug = false`.
- `cargo check` instead of `build` while editing. Give rust-analyzer its own `targetDir`, so that it and the terminal don't block each other.
- `cargo tree -d` shows packages compiled in two versions, `cargo tree -e features` who turns on heavy features. Try `default-features = false`.
- Generic code is compiled again for every type. `cargo llvm-lines` lists the worst.
- `lto` and `codegen-units = 1` only in the profile you ship.

## TypeScript and bundlers

- `npx tsc --noEmit --extendedDiagnostics`: a high number of files means that too much is included. Look with `--explainFiles`, and set `types` and `include`.
- Version 7 is roughly ten times faster than 5 or 6. If the project is stuck on an older version because of one tool, both can be installed side by side.
- Check time in a few types: `--generateTrace trace`, then `npx @typescript/analyze-trace trace`. Typical are huge unions, and inferred types of large schemas or routers. Name them with an explicit type.
- `incremental: true`, or project references with `tsc -b` for several packages.
- Don't check types in the bundler step. Run it beside it.
- ESLint with type information often takes longer than the build. `$env:TIMING=1; npx eslint .` shows the rules.
- Vite: a slow first page in development comes from barrel files that pull in hundreds of modules. Import from the file itself. `npx vite --debug transform` lists slow files. `npx vite build --profile` records a CPU profile. Vite 8 uses Rolldown, so leftovers like `esbuild` options and Babel plugins may be what's slow now.

## C and C++

- `/MP` for MSBuild, or the Ninja generator, which is faster anyway. `cmake --build build --parallel`.
- `cl /Bt+` shows the time of each phase per file, `/d1reportTime` the time per header. For the whole build use `vcperf`. Clang: `-ftime-trace`.
- The usual finding is one header that everyone includes and that pulls in `windows.h`, `<regex>`, ranges or Boost. Remove includes from headers with forward declarations, or put the stable ones into a precompiled header (`target_precompile_headers`).
- Linking: `lld-link`, and `/INCREMENTAL` for debug builds. No `/LTCG` in the edit loop. `/DEBUG:FASTLINK` no longer works in Visual Studio 2026, which warns and writes the full debug file instead.
- `sccache` or `ccache` for clean builds. With MSVC use `/Z7`, because `/Zi` writes a shared file that prevents caching.

## .NET and Gradle

- .NET: `dotnet build --no-restore` after a separate restore. Many small projects cost more than fewer large ones. Analysers can take half the time: compare with `-p:RunAnalyzers=false`, and see `-p:ReportAnalyzer=true`.
- Gradle: configuration cache and build cache in `gradle.properties` (`org.gradle.configuration-cache=true`, `org.gradle.caching=true`, `org.gradle.parallel=true`), and `--scan` or `--profile` for the times. KSP instead of kapt.

## On CI

Cache downloads keyed by the lockfile, and the compiler's output only if restoring is quicker than building. Build once and hand the result to the following jobs. Start slow independent parts in parallel. Skip what the change can't affect.

## Windows

Real-time scanning costs a lot when thousands of small files are written. A Dev Drive (ReFS) with performance mode is Microsoft's own solution. An exclusion for the build folder works too, but it lowers protection. Describe both and let the user decide. Never build inside a OneDrive folder.

## Check

Report the three cases before and after, from the same machine, with the number of runs. Then make sure that you didn't trade correctness: edit a header, a config file and a generated input, and see each of them cause the rebuild it should. A clean build and an incremental one must give the same program.
