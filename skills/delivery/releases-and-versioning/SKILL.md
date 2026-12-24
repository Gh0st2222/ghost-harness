---
name: releases-and-versioning
description: Choose version numbers, write changelogs, tag and publish to npm, PyPI, crates.io or GitHub Releases. Use when cutting a release or publishing a package.
---

# Cutting a release

## The number

Look at what changed since the last tag, and compare the public interface, not the commit titles:

```powershell
$last = git describe --tags --abbrev=0
git --no-pager log "$last..HEAD" --oneline --no-merges
git --no-pager diff "$last..HEAD" --stat
```

| Change | Library (semantic versioning) |
|---|---|
| Something that worked no longer does: removed or renamed, stricter input, other default, other error type, higher minimum version of the runtime | Major |
| New function, option or field that nobody has to use | Minor |
| Repairs without a new interface | Patch |

- Before 1.0, `0.x` counts as major and `0.x.y` as the rest. Package managers treat `^0.3.1` accordingly.
- A repair that many people must react to is a breaking change, whatever its size.
- Tools find what people overlook: `cargo semver-checks`, `griffe check` for Python, `attw --pack` and `publint` for npm, package validation in .NET (`EnablePackageValidation`).
- Applications for end users don't need this scheme. Use a date (`2026.5.1`) or simple counting, but remember that Windows Installer compares only the first three numbers, each at most 255, 255 and 65535.
- Pre-releases: `2.0.0-beta.1`, in Python `2.0.0b1`. On npm publish with `--tag next`, or everyone gets it.

Propose the number with the reason, and let the user decide on a major version.

## The changelog

Written for the people who use it, by effect:

```markdown
## 2.0.0 (2026-05-12)

### Breaking
- `parse()` throws `ParseError` instead of returning `null`. Wrap calls in `try`, or use the new `tryParse()`.
- Node 20 is no longer supported.

### Added
- `format({ locale })` writes dates in the reader's language.

### Fixed
- Files over 2 GB no longer stop at 99%.
```

Each breaking entry says what to do. Leave out internal work, updated development packages and merge commits. Name security repairs with their number. Say thanks to outside contributors if the project does.

Tools: Changesets suits repositories with several npm packages, `release-please` suits conventional commit messages. If the project has one, use it instead of editing by hand. For a small project a hand-written section is best.

## Order

1. Main branch is green and clean: `git status`, tests, build.
2. Set the version in **all** places: manifest, lockfile, `__version__`, installer, README. Search for the old number. `npm version 2.0.0 --no-git-tag-version`, `uv version 2.0.0`, `cargo set-version` (from cargo-edit).
3. Changelog.
4. Build the package and look inside (below).
5. Commit, tag `v2.0.0` with annotation (`git tag -a v2.0.0 -m "v2.0.0"`), push commit and tag. One tag at a time: `git push origin v2.0.0`, not `--tags`.
6. Publish.
7. Install from the registry in an empty folder.
8. GitHub Release with the changelog text and files.

Steps 5, 6 and 8 reach other people and can't be fully undone. Do them only when the user has asked for the release, and show the number, the text and the file list beforehand.

## What's in the package?

| | Look | Publish |
|---|---|---|
| npm | `npm pack --dry-run`, then install the `.tgz` elsewhere | `npm publish --access public` |
| PyPI | `uv build`, then list the wheel: `python -m zipfile -l dist\x.whl` | `uv publish`, first to TestPyPI if it's a new name |
| crates.io | `cargo package --list`, `cargo publish --dry-run` | `cargo publish` |
| NuGet | `dotnet pack`, open the `.nupkg` as ZIP | `dotnet nuget push` |

Missing: type definitions, `dist`, data files, licence. Too much: `.env`, tests with customer data, source maps by mistake, 40 MB of screenshots. On npm the `files` list in `package.json` is safer than `.npmignore`.

## Publishing from CI

Best without a stored key, through trusted publishing: the registry accepts a particular workflow in a particular repository. Set it up on the registry's website once. This is the user's step.

```yaml
on:
  push:
    tags: ["v*"]
jobs:
  npm:
    runs-on: ubuntu-latest
    environment: release
    permissions:
      contents: read
      id-token: write
    steps:
      - uses: actions/checkout@v7
      - uses: actions/setup-node@v7
        with: { node-version: 24, registry-url: "https://registry.npmjs.org" }
      - run: npm ci
      - run: npm test
      - run: npm publish
```

It needs npm 11.5.1 and Node 22.14 or later, and doesn't work on self-hosted runners. For PyPI use `pypa/gh-action-pypi-publish` with the same permission. Don't use a dependency cache in the publishing job, because a poisoned cache would end up in the package. Compare the tag with the version in the manifest, and stop if they differ.

GitHub Release: `gh release create v2.0.0 --title "2.0.0" --notes-file notes.md dist\setup.exe`. Add checksums for programs people download: `Get-FileHash dist\* -Algorithm SHA256`.

## When something went wrong

Never use a number twice, and never move a published tag. Registries refuse the same version again, and caches hold the old one.

- Publish a repaired patch version at once.
- **npm:** `npm deprecate "pkg@2.0.0" "Broken on Windows, use 2.0.1"`. `unpublish` is possible only within 72 hours and under conditions. Put `latest` back with `npm dist-tag add pkg@1.9.4 latest`.
- **PyPI:** "yank" on the website. Fixed versions still find it, new installations don't.
- **crates.io:** `cargo yank --version 2.0.0`.
- If a secret was in the package, revoke it immediately. Removing the package doesn't help.

## Several supported versions

Repair on the main branch, then `git cherry-pick -x` onto `release/1.x`, and tag there. On npm publish older lines with their own tag (`--tag v1`), or `latest` points to an old version. Announce how long the old line gets repairs.

## Check

In an empty folder, install the published version by name and run the first example from the README. Look at the page in the registry: README shown, licence, links, version. For programs download the file as a user would, and start it on a machine without developer tools. Then report the number, links to package and release, and anything that's still to be done by hand.
