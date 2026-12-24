---
name: split-large-files
description: Break a file of a thousand lines or more into modules without breaking imports, load order or git history. Use when a file or class is too big and should be split up.
---

# Splitting a large file

Move code, don't retype it. Writing the new files from memory drops comments, changes small conditions and loses functions, and nobody notices in a 2,000-line diff. Cut by line ranges with a script or an editor command, then fix imports.

## Decide where to cut

List the top-level symbols with line counts and what uses what:

```powershell
git grep -nE "^(export )?(async )?(function|class|const|type|interface) " -- src/big.ts   # adapt to the language
```

Then group by reason to change. Good signs for a group:

- its functions share private helpers or the same data, and few others touch them
- you can name it after something in the subject: `invoice-totals`, `session-store`
- one sentence without "and" describes it

Bad cuts, all common: `utils`, `helpers`, `types`, `constants` or `part2` files; one file per function; layers cut through a feature so that every change touches four files. Types belong next to the code that owns them.

Aim for 150 to 500 lines, but a cohesive 700-line parser is fine. If two groups call each other in both directions, they're one group, or a third piece is hiding in there that both need.

## Order of work

1. Get the build and tests green, and note the numbers of tests and exported symbols.
2. Start with the leaves: pure functions and types that import nothing from the rest of the file.
3. Move one group. Build. Run the tests. Continue.
4. Leave the class or function that everything hangs on for last. Often it can stay in the original file, now short.
5. Keep the original path working as the public entrance, re-exporting what others import:

```ts
// big.ts
export { parseInvoice } from "./invoice/parse.js";
export type { Invoice } from "./invoice/types.js";
```

Update callers inside the project to the new paths and delete the re-exports, unless the file is the public surface of a package. There they stay.

A long class can't be cut like a file. Find the fields used by only some of the methods, and move those fields and methods together into a new class that the old one holds. C# `partial` or mixins only hide the size.

## What breaks

**Circular imports.** The original file imports the new one, and the new one imports a helper from the original. Symptoms: `Cannot access 'x' before initialization` or `undefined is not a function` in JavaScript, `partially initialized module` in Python. Move the shared helper to a file of its own. An import inside a function is a stopgap, not the fix. `import type` in TypeScript never causes a cycle at runtime.

**Module state.** `let current = null` at the top of a file was shared by everything in it. In JavaScript an imported binding can't be assigned from outside. In Python, `from state import current` copies the value once and never sees later changes. Move the variable together with all functions that write it, and export functions, not the variable.

**Code that runs on import.** Registrations, prototype patches, `app.use(...)` and CSS imports ran in file order. List them before you cut, and keep that order in one place in the entry file. Bundlers may drop a file that's imported only for its effect if `package.json` says `"sideEffects": false`.

**Names found by text.** Search for the old module path in strings: test mocks (`vi.mock("./big")`, `patch("app.big.now")`), pickled classes, dependency injection by name, reflection, config files, `Dockerfile`, docs. In Python, `patch` must name the module where the function is now looked up, so mocks can stop working silently and let the real call through.

**Visibility.** Rust items need `pub(crate)` or `pub(super)` after the move, and private fields may have been reached directly. In C++, `static` and anonymous-namespace functions must get a header declaration, and inline or template code has to be in the header.

**CSS.** Order decides between equal selectors. Split by component only after wrapping the parts in `@layer`, or keep the imports in the original order and compare screenshots.

## Keep the history readable

If the user wants commits: one commit that only moves, then others for edits. `git blame -C -C` follows lines moved between files. If the move also changed indentation, record the commit's hash in `.git-blame-ignore-revs`. GitHub reads it by itself, and git does after `git config blame.ignoreRevsFile .git-blame-ignore-revs`.

## Prove that nothing changed

```powershell
git add -A -N
git --no-pager diff | Where-Object { $_ -match '^[-+]' -and $_ -notmatch '^(\+\+\+|---) ' } |
  Group-Object -CaseSensitive { $_.Substring(1).Trim() } |
  Where-Object { @($_.Group -like '+*').Count -ne @($_.Group -like '-*').Count } | ForEach-Object Group
```

This hides every line that was removed in one place and added in another, whatever its indentation. What it prints is an edit, and it should be only imports, exports and visibility. It doesn't notice a changed order, so read moved blocks once where order matters. In a terminal, a person sees the same with `git diff --color-moved=dimmed-zebra --color-moved-ws=allow-indentation-change`.

Then compare the numbers: the same count of tests, the same exported names, and a total line count that grew only by headers and imports. A total that shrank means something was lost. For a web bundle, compare its size as well, because a barrel file can pull a whole folder into a page that needed one function.
