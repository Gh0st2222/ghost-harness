---
name: dependency-upgrades
description: Upgrade packages or a framework across major versions in safe steps. Use for outdated dependencies, breaking changes, peer conflicts or lockfile trouble.
---

# Upgrading packages and frameworks

## Overview and grouping

```powershell
npm outdated            # pnpm outdated -r, uv tree --outdated, cargo update --dry-run, dotnet list package --outdated
```

Three groups, three ways:

1. **Patch and minor versions of everything:** in one step, tests, one commit.
2. **Major versions of small, independent packages:** one commit each.
3. **Frameworks, compilers, test runners, build tools and database drivers:** each a piece of work of its own, with its attached packages (React with its types, Next with its ESLint config).

Order: first the runtime (Node, Python, .NET), then the build tool and TypeScript, then the framework, then the rest. Look at the end-of-support dates to decide what's urgent.

Don't upgrade what wasn't asked for. If the task is "Next to 16", leave the date library alone, unless it's in the way.

## Before you start

- Tests green and a build that works, on a clean branch. Note the numbers of tests, warnings and bundle size.
- If the project hardly has tests, write down the five or so central actions, and take screenshots or save the responses. Otherwise you have nothing to compare with.
- Read the official upgrade guide **for every major version in between**, plus the changelog. Write a list: "affects us" with the files, "doesn't affect us". Search the code for each removed name. That's quicker than fixing errors one after another, and finds changes that raise no error, such as new defaults.

The dangerous ones are silent: caching on or off, another time zone, stricter cookies, another order, `null` instead of `undefined`, a different rounding rule, new escaping.

## One major version at a time

From 14 to 16 go through 15, if the guides or codemods assume it. On each stage:

1. Remove deprecations in the *old* version first. Its warnings tell you what the next one removes.
2. Run the official codemod, and commit its result separately. Examples: `npx @next/codemod@canary upgrade latest`, `npx sv migrate`, `npx @tailwindcss/upgrade`, `npx storybook@latest upgrade`, `ng update`.
3. Read its diff, and search for the comments codemods leave where they couldn't decide.
4. Raise the version, install, and correct type errors, then tests, then warnings.
5. Use the program. Compare with your notes.
6. Commit, and only then the next stage.

Mixing upgrade, restructuring and formatting in one commit makes finding a later error very hard.

## Conflicts between versions

`ERESOLVE could not resolve`, "conflicting dependencies":

1. Read the message from the bottom: *who* demands *which* version of *what*. `npm ls <name>`, `npm explain <name>`, `pnpm why`, `uv tree --invert --package <name>`, `cargo tree -i <name>`.
2. Is there a newer version of the package that's in the way? Usually that's the answer: `npm view <name> peerDependencies versions --json`.
3. If not: is it abandoned? Look for the successor or a replacement.
4. If the demand is only too cautious (works in fact, but states `react@^18`), use `overrides` for exactly this pair, with a comment and a link to the issue.

`--legacy-peer-deps` and `--force` aren't solutions, since they hide all conflicts, for everyone after you as well.

"Invalid hook call", `instanceof` that suddenly fails, or two contexts that don't see each other mean that a package exists twice. `npm ls react` shows it, `npm dedupe` helps often.

## Lockfile

- Never delete it "to clean up". That raises hundreds of packages at once, unnoticed. Update precisely: `npm update <name>`, `uv lock --upgrade-package <name>`, `cargo update -p <name> --precise 1.2.3`.
- Merge conflicts in it: take one side entirely, and run the install command again. Don't merge by hand.
- `npm ci` complains that manifest and lockfile don't match: run `npm install` with the npm version the project uses, and commit both.
- If the diff is enormous after a small change, the version of the package manager differs. Look at `packageManager` in `package.json`.

## Types of traps

- **Major version of Node:** native modules need to be built for it. `NODE_MODULE_VERSION` in the error means: install again.
- **A package became ESM only:** `require()` works from Node 22.12 on. Jest in particular needs configuration.
- **Minimum versions rise:** check CI, Docker image, `engines`, hosting platform and colleagues' machines.
- **Types packages** must match the major version of the library, and disappear when it brings its own.
- **Transitive:** the lockfile has a newer one, although `package.json` is unchanged.
- **Python:** no ready-made wheel for the newest Python version yet. `Failed building wheel` is the sign. Take the previous Python version.
- **Two weeks after a major release** many attached packages aren't ready. Waiting is a valid recommendation.

## When you get stuck

If more than half a day goes into one incompatible package, stop, and offer the user the choice: replace it, stay on the older version (until when does it get repairs?), or patch it (`pnpm patch`, `patch-package`) with a note on when the patch can go.

If something broke and you don't know through which of 40 packages: go back to the old lockfile, and take over half of the changes at a time.

## Check

- Clean install, build, tests, linter: compare with the numbers noted at the start. No new warnings in the console.
- Search for leftovers: old names, compatibility switches, both old and new config file.
- Bundle size and start time against before.
- Try the central actions in the production build, on the oldest supported runtime and browser.

Report from which to which version, what had to be changed in the code, silent changes that affect users, and what was deliberately left behind.
