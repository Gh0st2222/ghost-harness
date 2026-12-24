---
name: library-api-design
description: Design the public functions and types of a library, SDK or shared module so they can grow without breaking callers. Use for a package's API. For REST endpoints use http-api-design.
---

# Designing a library's public API

Everything you export becomes a promise. Adding later is free and removing isn't, so when you doubt whether something should be public, keep it private.

## Write the calls first

Before any types, write three pieces of calling code as a user would: the simplest case, the common case with one option, and the case where something fails. Implement only what these need.

The simplest case should take one import and one or two lines. If it needs a builder, a config object and a client, add a function with defaults on top of them.

## Shape of functions

- **Parameters:** up to two required values as positions, everything else in one options object (keyword-only arguments in Python: `def load(path, *, encoding="utf-8")`). A third position can't be added later without confusion. Named options can.
- **No boolean positions.** `resize(img, true)` can't be read at the call. Use an option, or a string union such as `fit: "cover" | "contain"`, which can also grow a third value.
- **Return an object when more could follow.** `{ rows }` can later gain `cursor`. A bare array can't. In Rust put `#[non_exhaustive]` on public structs and enums that may grow, from the first release, because adding it later is itself a break.
- **One return type.** Don't return a string or a list depending on an option. Make two functions.
- **Absence and failure are different.** `find` returns nothing when there is no match and raises when the lookup itself failed.
- **Accept wide, return narrow.** Take `Iterable` or `&str` or `IEnumerable<T>`, and return the concrete list. Callers can't rely on what the type doesn't promise, but they do rely on what they see, so don't return a live internal collection.
- **Resources:** whatever opens must have a clear close in the language's own form (`using`, `with`, `Drop`, `defer`). Don't close a stream or client that the caller passed in.

## Things that become part of the API by accident

- **Types of your dependencies.** If a signature mentions `reqwest::Client` or a Zod schema, a major version of that package is a major version of yours. Wrap it, or name it on purpose as a peer dependency.
- **Error types and codes.** People branch on them. Give errors a stable code or type and say so. Message text may then change freely.
- **Order, timing and threads.** Sorted output, whether a callback runs before or after the function returns, on which thread. Decide and document it. A callback that is sometimes synchronous and sometimes not causes bugs for every caller.
- **Deep imports.** Without an `exports` map in `package.json`, every file is public. In Python, define `__all__` and prefix internal modules with `_`.
- **Global state.** A module-level `configure()` breaks as soon as two parts of a program use the library. Return an instance that holds the settings.

Never log to the console, call `exit`, read environment variables or install global handlers from library code. Take a logger or a callback, or use the platform's logging facade (`logging.getLogger(__name__)`, `tracing`, `ILogger`).

## What counts as breaking

Obvious: removing, renaming, or adding a required parameter. Often missed:

| Change | Why it breaks |
|---|---|
| Adding a value to a returned enum or union | Exhaustive matches stop compiling, others fall through |
| Adding a method to an interface or trait that users implement | Their types no longer satisfy it. Give it a default body |
| Accepting less, or validating more strictly | Calls that worked now fail |
| Changing a default | Same code, different result |
| Making a sync function async | Every caller changes |
| Raising the minimum runtime or language version | Install or build fails. State your policy in the README |
| C#: adding an optional parameter | Compiled callers fail with `MissingMethodException`. Add an overload |
| Changing a public type so it's no longer `Send`, serialisable or comparable | Compiles for you, not for them |

To retire something: add the replacement, mark the old one deprecated with the name of the new one and the version of removal, make the old one call the new one, and remove it in the next major version.

## Check with tools

Run the one for your language against the last release:

- TypeScript: `npx publint` and `npx @arethetypeswrong/cli --pack .` find broken `exports` and types. To see the public surface, read the generated `.d.ts`, not the source.
- Rust: `cargo semver-checks`, and `cargo doc --open` to see what is public.
- .NET: `<EnablePackageValidation>true</EnablePackageValidation>` with `<PackageValidationBaselineVersion>`.
- Python: `griffe check <package> --against <tag>`.
- Go: `gorelease` from `golang.org/x/exp`. From version 2 on, the module path must end in `/v2`.

Then do the test that finds the most: pack the library the way it will be published, install that package in an empty project, and compile your three examples there. Importing from the source folder hides missing files, missing types and undeclared dependencies.

Ask one more question of the result: what will the first feature request be, and can it be added without breaking anyone? If not, change the shape now.
