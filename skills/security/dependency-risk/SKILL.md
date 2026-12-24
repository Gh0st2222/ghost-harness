---
name: dependency-risk
description: Judge whether a package is safe to add and sort real risks from audit noise. Use before installing something, for npm audit or CVE reports, or a compromised package.
---

# Judging packages

## Before adding one

1. **Do you need it?** For something under about 50 lines that won't change (a debounce, a date format, a slug), write it or use the platform. For cryptography, parsing, time zones, sanitising HTML and authentication, take the package.
2. **Is it already there?** Search the lockfile. A second library for the same job is worse than a slightly unsuitable first one.
3. **Is it the right name?** Models invent packages, and attackers register the invented names. Look at the page in the registry before installing, never rely on memory:

```powershell
npm view <name> name version time.modified repository.url maintainers scripts dependencies dist.unpackedSize
curl.exe -s https://api.npmjs.org/downloads/point/last-week/<name>
```

For Python look at `https://pypi.org/project/<name>/`, for Rust use `cargo info <name>`. Go to the repository from the project's own website or documentation, and compare the install command there with yours. Warning signs: created a few weeks ago, almost no downloads, a name one letter away from a known one, no repository or one that belongs to a different project.

4. **Is it alive?** Last release, answered issues, more than one maintainer. Old and finished is fine for small things, but not for something that reads untrusted data or follows a changing API.
5. **What does it bring along?** Number of dependencies, size, install scripts, native code.
6. **Licence:** MIT, BSD, Apache and ISC are simple. GPL and AGPL affect how you may distribute your own program. No licence means no permission. Name anything unusual to the user.

Tell the user in one line why you chose it. Install it with the project's own tool, so that the lockfile is updated, and look at the lockfile's diff.

## Protection against taken-over packages

Most malicious versions are found within a day or two. So the most effective single measure is waiting:

- pnpm: `minimumReleaseAge` in `pnpm-workspace.yaml`, in minutes
- npm 11 (newer releases) and 12: `min-release-age=3` in `.npmrc`, in days
- uv: `exclude-newer = "3 days"` under `[tool.uv]`
- Renovate: `minimumReleaseAge`, Dependabot: `cooldown`

Leave a way around it for urgent security fixes.

Further:

- CI installs exactly the lockfile: `npm ci`, `pnpm install --frozen-lockfile`, `uv sync --locked`, `cargo build --locked`. Commit the lockfile.
- Install scripts run code on your computer. pnpm and npm 12 block them until you allow the package (`allowBuilds` in pnpm, `npm approve-scripts` in npm). In npm 11 and older they run: set `ignore-scripts=true`, and rebuild the few packages that need it. If a native package fails after an upgrade, a blocked script is the first suspect.
- Private package names belong to a scope that's bound to your registry. Otherwise a public package with the same name can be taken instead.
- GitHub Actions locked by `gh actions-lock` or by full commit id, not by tag.

## `npm audit` and CVE reports

The number of findings says little. For each one, answer in order, and stop at the first no:

1. **Is the vulnerable version really installed?** `npm ls <name>`, `pnpm why`, `uv tree --invert --package <name>`, `cargo tree -i <name>`.
2. **Does it reach production?** A build tool that only sees your own files is rarely at risk from a slow regex. `npm audit --omit=dev` shows the rest.
3. **Is the vulnerable function used?** Read the advisory, not only the score. "Prototype pollution in `merge()`" doesn't concern you if only `format()` is called.
4. **Can an attacker supply the input?** From the network without signing in is urgent. From your own configuration file isn't.

Then sort:

| | |
|---|---|
| Reachable by strangers, or listed as exploited (CISA KEV) | Today |
| Reachable with an account | This week |
| Not reachable | With the next regular update. Write down the reason |
| No fix exists | Work around it, limit the input, or replace the package |

Fixing:

- First update the package you use directly. Often a newer version brings the repaired one with it.
- If it doesn't: `overrides` in npm, `overrides` in `pnpm-workspace.yaml`, `resolutions` in Yarn, `[tool.uv] override-dependencies`. Within the same major version, with a comment on when it can go.
- `npm audit fix --force` installs new major versions, and sometimes old ones. Don't run it. `npm audit fix` without it is fine, if you read the diff.
- Record exceptions with reason and end date where the tool can read them, instead of switching off the check.

Tools: `pip-audit`, `cargo audit` or `cargo deny`, `govulncheck ./...` (which checks whether the function is really called), `dotnet list package --vulnerable --include-transitive`, `osv-scanner` for mixed projects.

## A package was compromised

1. Find out the affected versions from the advisory, and compare with the lockfile and its history: `git log -p -S"<name>@<version>" -- package-lock.json`.
2. Don't install, build or start anything until that's clear. Look at the lockfile only.
3. If an affected version was installed anywhere, on a developer's PC or in CI, assume that every secret reachable there has been read: npm and GitHub tokens, SSH keys, cloud keys, `.env`, browser sessions. Rotate them from a clean machine, starting with those that can publish.
4. Search for traces named in the advisory: added workflows, new repositories, startup entries, packages published by you.
5. Pin the last good version, empty caches (`npm cache clean --force`, the pnpm store, CI caches), delete `node_modules`, and install anew.
6. Tell the user clearly what's certain, what's possible and what they must do themselves. For company machines, inform security before cleaning up, since cleaning destroys evidence.

## Check

After a change: a clean install from the lockfile, build and tests pass, and the finding is gone from a new scan. Report the number by class ("2 reachable and fixed, 31 in build tools without effect, 1 without a fix, worked around by ..."), not "all vulnerabilities fixed".
