---
name: monorepo-setup
description: Put several packages or apps in one repository with workspaces, shared config, task caching and clear boundaries. Use for pnpm, Turborepo, Cargo or uv workspaces.
---

# Several packages in one repository

Worth it when parts change together: an app with its API and shared types, or a library with its adapters. Not worth it for projects that only belong to the same company. With two packages workspaces are enough. A task runner pays off when the whole build takes more than about two minutes or there are more than five packages.

## Layout

```
apps/web        deployable, nobody imports it
apps/api
packages/ui     imported by others
packages/config shared tsconfig and lint settings
```

Dependencies point one way: apps to packages, never the reverse, and no circles. A package needs a purpose you can state in half a sentence. No `packages/shared` or `utils`, since everything ends up there and every change rebuilds all. Split off a package at the second real user, not beforehand.

## pnpm

```yaml
# pnpm-workspace.yaml
packages: ["apps/*", "packages/*"]
catalog:
  react: ^19.3.0
  typescript: ^7.1.0
  zod: ^4.6.0
```

```json
{
  "name": "@acme/web",
  "private": true,
  "dependencies": { "@acme/ui": "workspace:*", "react": "catalog:" }
}
```

- `workspace:*` makes sure that the local version is used. It's replaced by the real number when publishing.
- `catalog:` keeps one version for all. Two versions of React or of an ORM lead to strange errors.
- Each package lists **everything** it imports. pnpm fails otherwise, npm and Yarn with hoisting don't, and then it breaks after a move or in Docker.
- Libraries that must exist only once (React) are `peerDependencies` in packages, plus `devDependencies` for their own tests.
- Install from the root only. One lockfile.
- Commands: `pnpm --filter @acme/web dev`, `pnpm --filter "...[origin/main]" test` (what changed and whoever depends on it), `pnpm -r build` in the right order.

npm has `"workspaces": ["apps/*", "packages/*"]` and `npm run test -w @acme/web`. It doesn't know `workspace:` or `catalog:`.

## Source or built?

Decide how packages offer their code:

**Source directly** (`"exports": { ".": "./src/index.ts" }`): no build step, changes are visible at once. Right for packages used only inside, whose users all run a bundler. The app's bundler must process them: Next.js needs `transpilePackages`, Vite does it by itself. Plain Node runs `.ts` files in workspaces, since they aren't below `node_modules` after resolving the link, but only code whose types can simply be removed.

**Built** (`dist` with `.d.ts`): for published packages, and for Node services with `enum` or JSX. Needs a build before use, and `dev` tasks that rebuild on change.

Offer both through a condition, if you need to: `"exports": { ".": { "development": "./src/index.ts", "types": "./dist/index.d.ts", "default": "./dist/index.js" } }`.

TypeScript: a `tsconfig.base.json` with shared rules, and one `tsconfig.json` per package with its own `include` and `types`. For large repositories `composite` and references with `tsc -b`. Don't point `paths` at other packages' folders, since that goes around `package.json`, and only works in the editor.

## Turborepo

```json
{
  "$schema": "https://turborepo.dev/schema.json",
  "tasks": {
    "build": { "dependsOn": ["^build"], "outputs": ["dist/**", ".next/**", "!.next/cache/**"], "env": ["API_URL"] },
    "test":  { "dependsOn": ["^build"] },
    "lint":  {},
    "dev":   { "cache": false, "persistent": true }
  }
}
```

`^build` means: first the `build` of the packages it depends on. Errors with the cache nearly always have one of these causes:

- **The output folder isn't in `.gitignore`:** it then counts as input, so every build changes the key and nothing is ever cached.
- **`outputs` is missing:** "cache hit", but no `dist` folder.
- **A variable is missing in `env`:** the staging build is delivered for production. That's the dangerous one. In strict mode, the default, undeclared variables aren't passed to the task, which shows the mistake.
- **An input outside the package** (a root config file): add it to `globalDependencies`.
- **The task isn't repeatable,** because it writes the time or reads the network.

`turbo run test --affected` for CI, which needs enough git history. `turbo run build --dry` shows what would run and why. Version 1 called `tasks` `pipeline`.

Nx is the choice if you want generators, enforced borders between modules and splitting over several machines. Don't add both.

## Cargo and uv

**Cargo:** `[workspace] members = ["crates/*"]`, `resolver = "3"` for a workspace without a root package, shared versions in `[workspace.dependencies]` and `serde.workspace = true` in the member. Shared `target` folder and `Cargo.lock`. Profiles count only in the root. `cargo test` in the root of a workspace with a main package tests only that one: `--workspace`. Building all together combines features, so a crate may only compile with its neighbours. Check with `cargo check -p name`.

**uv:** `[tool.uv.workspace] members = ["packages/*"]`, and in the user `[tool.uv.sources] acme-core = { workspace = true }`. One lockfile, one environment and one `requires-python` for all. If two members need contradictory versions, they don't belong in one workspace. Python doesn't notice missing dependencies between members, because all share the environment. Test with `uv run --package name --isolated`.

## Docker and CI

- Copying the whole repository into each image destroys the cache. `turbo prune @acme/api --docker` or `pnpm deploy --filter @acme/api --prod out` give only what's needed.
- Build on CI only what's affected, but everything on the main branch.
- Required checks that are skipped by path filters block pull requests. Use one closing job that always runs and collects the results.

## Bringing in existing repositories

Move with history: `git filter-repo --to-subdirectory-filter apps/api` in a **fresh clone**, then add it as a remote and `git merge --allow-unrelated-histories`. One project at a time, first unchanged and working in its new folder, then share configuration, then unify versions. Tags may collide, so rename them before (`--tag-rename '':'api-'`).

## Check

- Fresh clone, one install command, one build command. Nothing else in the README.
- `build` twice: the second takes under a second or so. Then change one line in `packages/ui`, and see exactly its users being rebuilt.
- Change an environment variable that ends up in the build. It must rebuild.
- Remove a dependency from a package's `package.json`, and see the check fail. `knip` finds missing and unused ones.
- Each package can be tested on its own.
