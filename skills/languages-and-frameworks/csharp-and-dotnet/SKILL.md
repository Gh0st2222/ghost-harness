---
name: csharp-and-dotnet
description: Write current C# on modern .NET - nullable types, async, dependency injection, records, spans, project files. Use for C# code, ASP.NET services or moving off .NET Framework.
---

# C# and .NET

Checked against .NET 11 and C# 15 (November 2026). .NET 10 is the long-term release, supported until November 2028. .NET 8 and 9 went out of support in November 2026. Read `<TargetFramework>` and `global.json` first, because the target decides the language version. Don't raise `<LangVersion>` to get newer syntax.

## Project files

```xml
<Project Sdk="Microsoft.NET.Sdk">
  <PropertyGroup>
    <TargetFramework>net10.0</TargetFramework>
    <Nullable>enable</Nullable>
    <ImplicitUsings>enable</ImplicitUsings>
    <TreatWarningsAsErrors>true</TreatWarningsAsErrors>
  </PropertyGroup>
</Project>
```

- Files are included automatically, so no `<Compile Include>`. Shared settings go into `Directory.Build.props`, versions into `Directory.Packages.props`. If the latter exists, a `PackageReference` must not have a version.
- Add packages with `dotnet add package X`, so the version comes from the feed.
- A single file runs without a project from .NET 10 on: `dotnet run tool.cs`, with `#:package Spectre.Console@0.49.1` at the top.
- Windows UI needs `net10.0-windows` plus `<UseWPF>` or `<UseWindowsForms>`.

## Nullable

Fix the design, not the warning. `!` silences the compiler and moves the crash. Use `required` properties or a constructor for things that must be there, and `string?` for things that may be missing. `?? throw new InvalidOperationException("...")` at the boundary beats `!` in ten places. Data from JSON or a database can be null despite the type: set `RespectNullableAnnotations = true` in `JsonSerializerOptions`.

## Async

- `.Result`, `.Wait()` and `GetAwaiter().GetResult()` deadlock in WPF, WinForms and old ASP.NET, and starve the thread pool elsewhere. Go async up to the entry point.
- `async void` only for event handlers, with a `try` around the whole body, because an escaping exception ends the process.
- Accept a `CancellationToken` as the last parameter and pass it to every call.
- `Task.Run` in a request handler gains nothing. In desktop apps it's right for computing.
- `ConfigureAwait(false)` in libraries. Not in UI code, and it has no effect in ASP.NET Core.
- A `ValueTask` may be awaited only once.
- `await using` for things that dispose asynchronously. `IAsyncEnumerable` with `[EnumeratorCancellation]` for streams.
- For a limited number at a time: `Parallel.ForEachAsync`.

## Dependency injection

- A singleton that receives a scoped service, such as a `DbContext`, holds on to it forever. This shows up as "A second operation was started on this context" or stale data. Inject `IServiceScopeFactory` or `IDbContextFactory<T>`, and set `ValidateScopes` and `ValidateOnBuild` to true.
- `HttpClient`: use `IHttpClientFactory`, or one static client with `PooledConnectionLifetime` set. A new client per request exhausts sockets.
- Settings: `AddOptions<MyOptions>().BindConfiguration("My").ValidateDataAnnotations().ValidateOnStart()`.
- Don't put an interface over every class. Add one when there are two implementations or a real boundary.

## Entity Framework

- `AsNoTracking()` or a projection with `Select(x => new Dto(...))` for reading. Loading whole entities to show three columns is the most frequent slowness.
- Two `Include` of collections multiply the rows. Use `AsSplitQuery()`.
- `ExecuteUpdateAsync` and `ExecuteDeleteAsync` for bulk changes. They skip the change tracker and interceptors.
- `ToList()` before `Where` loads the table.
- Look at the SQL with `ToQueryString()`.

## Current syntax

| Old | Now |
|---|---|
| Constructor that only assigns fields | Primary constructor: `class Mailer(ISmtp smtp)`. The parameter can be reassigned, so keep a `readonly` field where that matters |
| Class with values and `Equals` | `record`, or `readonly record struct` for small values |
| `new List<int> { 1, 2 }`, `Array.Empty<T>()` | `[1, 2]`, `[]` |
| Backing field for one check | `field` keyword: `set => field = value.Trim();` (C# 14) |
| `if (x != null) x.Name = n;` | `x?.Name = n;` (C# 14) |
| Static class with `this T` methods | Still fine. `extension(T x) { }` blocks also allow properties (C# 14) |
| `object` as a lock | `System.Threading.Lock` (.NET 9) |
| Class hierarchy for a closed set of cases | `union Shape(Circle, Square)` or a `closed` class, both checked for completeness in `switch` (C# 15) |
| Newtonsoft.Json by reflex | `System.Text.Json`. It's case-sensitive and ignores fields by default, unlike Newtonsoft |
| `Startup.cs`, `WebHost` | `WebApplication.CreateBuilder(args)` |
| Swashbuckle in the template | `builder.Services.AddOpenApi()` and `app.MapOpenApi()` |

Records compare lists by reference, so two records with equal lists aren't equal.

## Performance

Measure with BenchmarkDotNet in Release. `Span<T>` and pooling belong on measured hot paths. The usual gains are elsewhere: string building in loops, LINQ over the same source several times (`IEnumerable` runs again on each use, so materialise once), logging with `$"..."` (use templates `"Order {Id}"`, or `[LoggerMessage]`), and exceptions as control flow.

## From .NET Framework

There is no direct replacement for Web Forms, WCF hosting (CoreWCF exists), AppDomains, Remoting or `BinaryFormatter`. Find these first, since they decide whether it's a port or a rewrite. Move libraries to `netstandard2.0` or multi-target, then the application. Registry, GDI+ and `System.Management` work through packages, only on Windows. Default text encoding is UTF-8, and old code pages need `CodePagesEncodingProvider`.

## Check

```powershell
dotnet build -warnaserror
dotnet test
dotnet format --verify-no-changes
dotnet list package --vulnerable --include-transitive
```

`dotnet test` exits with 0 in a project without tests, so read the count. If a build says a file is locked, a running copy or `VBCSCompiler` holds it: `dotnet build-server shutdown`.
