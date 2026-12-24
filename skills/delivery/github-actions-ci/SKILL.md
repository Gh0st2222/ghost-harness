---
name: github-actions-ci
description: Write and fix GitHub Actions workflows - triggers, caching, matrices, permissions, secrets, pinned actions. Use for CI setup, slow or failing workflows and publishing from CI.
---

# GitHub Actions

Checked in December 2026. Current major versions: `actions/checkout@v7`, `actions/setup-node@v7`, `actions/setup-python@v7`, `actions/cache@v6`, `actions/upload-artifact@v7`, `docker/build-push-action@v7`. Before writing any other, look it up: `gh api repos/OWNER/REPO/releases/latest --jq .tag_name`.

## A sound start

```yaml
name: CI
on:
  push:
    branches: [main]
  pull_request:

permissions:
  contents: read

concurrency:
  group: ${{ github.workflow }}-${{ github.ref }}
  cancel-in-progress: ${{ github.event_name == 'pull_request' }}

jobs:
  test:
    runs-on: ubuntu-latest
    timeout-minutes: 15
    steps:
      - uses: actions/checkout@v7
      - uses: actions/setup-node@v7
        with:
          node-version-file: .nvmrc
          cache: npm
      - run: npm ci
      - run: npm run lint
      - run: npm test
```

- `on: [push, pull_request]` runs everything twice for branches of your own. Limit `push` to `main`.
- `timeout-minutes` always. The default is six hours.
- `permissions` at the top, as small as possible, and more only in the job that needs it.
- Run the same commands as developers do, from scripts in the project. Logic inside YAML can't be tested locally.

## When it doesn't start or a step is skipped

- **Doesn't start at all:** wrong branch filter, YAML error (see the Actions tab), file not on the default branch (required for `schedule` and `workflow_dispatch`), or pushed by `GITHUB_TOKEN`. Events caused by that token don't start further workflows. Use a GitHub App token, or `workflow_run`.
- **A required check stays "waiting":** the workflow was skipped by `paths`. Move the filter into the job with `if:`, since a job skipped this way counts as passed.
- **`if: ${{ env.X }} == 'a'` is always true.** Everything outside the braces is text. Write `if: env.X == 'a'`.
- `if: failure()` and `if: always()` are needed for steps after a failure. Prefer `!cancelled()` to `always()`.
- Every value of `inputs` through `github.event.inputs`, and every step output, is text: `'false'` counts as true. Compare with `== 'true'`.
- Each `run` starts a new shell. Hand values over with `echo "name=value" >> "$GITHUB_OUTPUT"` or `"$GITHUB_ENV"`. On Windows runners the shell is PowerShell: `"name=value" >> $env:GITHUB_OUTPUT`, or set `shell: bash`.
- `bash` stops at the first failing command, but a pipe hides the failure of its first part unless you name the shell explicitly (`shell: bash` adds `pipefail`).
- Schedules run in UTC, late under load, and get switched off in public repositories after 60 days without activity. Avoid the full hour.

## Security

**Untrusted text.** A pull request title, branch name or comment put into a `run` block becomes code:

```yaml
- run: echo "$TITLE"                 # right
  env:
    TITLE: ${{ github.event.pull_request.title }}
- run: echo "${{ github.event.pull_request.title }}"   # wrong: runs $(...) from the title
```

**Foreign pull requests.** `pull_request` from a fork gets no secrets and a read-only token. That's intended. `pull_request_target` has both, so it must never run the pull request's code. `actions/checkout` refuses to fetch it there unless `allow-unsafe-pr-checkout` is set. Split instead: test with `pull_request`, then comment in a second workflow through `workflow_run`.

**Other people's actions.** Tags can be moved. Lock them: the extension `gh actions-lock` writes `.github/workflows/actions.lock` with the commit of every action, including those used by other actions. Without a lockfile, use the full commit id with the version as a comment, `uses: owner/x@<40 characters> # v2.1.0`, and let Dependabot update it.

**Lasting keys.** Replace them with OIDC: `permissions: id-token: write` and the provider's login action, limited on the provider's side to this repository and environment. npm, PyPI and crates.io support publishing this way. For production use an `environment` with required reviewers.

Self-hosted runners don't belong in public repositories, as anyone can run code on them.

## Speed

Look at the run's timing first. Then:

1. **Cache downloads** through the `setup-*` actions. For others:

```yaml
- uses: actions/cache@v6
  with:
    path: ~/.cache/thing
    key: thing-${{ runner.os }}-${{ hashFiles('**/thing.lock') }}
    restore-keys: thing-${{ runner.os }}-
```

A key that exists is never overwritten, so the content's version must be in the key. A branch can read caches of its own and of the default branch, not of siblings. Don't cache `node_modules`. For Rust use `Swatinem/rust-cache`.

2. **Parallel jobs** for lint, types and tests. Each has to check out and install, about 20 to 60 seconds, so don't split tiny steps.
3. **Split tests:** `matrix: { shard: [1, 2, 3, 4] }` with `--shard=${{ matrix.shard }}/4`.
4. Build once, and pass it on with `upload-artifact` and `download-artifact`. Names must be unique within a run: `name: report-${{ matrix.shard }}`.
5. Matrix only where it finds something: oldest and newest version, plus Windows if you support it. `fail-fast: false` to see all results.

Windows and macOS runners are slower, and cost more in private repositories.

## Windows runners

- `git config --global core.autocrlf false` before the checkout, or a `.gitattributes`, if line endings break tests.
- `windows-latest` changes its image and Visual Studio version. Name a version (`windows-2025`) for reproducible native builds.

## Fixing a failing run

```powershell
gh run list --limit 5
gh run view <id> --log-failed
gh run rerun <id> --failed --debug
```

Read the first error, not the last. Then reproduce the exact command locally with a clean checkout and the lockfile. If it only fails there, compare versions (printed by the `setup` steps), case of file names (Linux is strict), time zone, missing environment variables, number of cores and a shallow clone (`fetch-depth: 0` for tags and history).

Don't push ten guesses. Check with `actionlint` locally, and put a temporary `workflow_dispatch` on a branch if you need to try things out.

## Check

- `actionlint` reports nothing. If it isn't installed, say so.
- Break something deliberately on a branch, and see the run turn red. A workflow that has never failed proves nothing.
- A second run on the same commit shows "Cache restored".
- A pull request from a fork passes without secrets.
- Pushing workflows and changing repository settings is the user's decision, unless they've asked for it.
