---
name: find-breaking-commit
description: Find which commit, dependency or setting broke something, with git bisect and comparison of environments. Use when it worked before, or works on one machine and not another.
---

# Finding what broke it

"It used to work" is the most valuable sentence in a bug report, because the search can be done by halving instead of thinking.

## 1. Establish both ends

You need a state where it demonstrably works and one where it doesn't, tested with the same steps. "It worked last month" isn't enough. Try a tag or commit from then, in a separate worktree, so that nothing of the user's is touched:

```powershell
git worktree add --detach ..\bisect-tmp v1.4.0
```

If the old commit fails as well, the code isn't what changed. Go to "Not the code" below. This happens often, and an hour of bisecting would end at a random commit.

## 2. Write a test script

It must answer with its exit code: 0 for good, 1 to 127 for bad, except 125 for "can't be tested, skip". Keep it outside the repository, since git changes the files in it.

```powershell
# C:\tmp\check.ps1
npm ci --silent *> $null
if ($LASTEXITCODE) { exit 125 }
npm run build *> $null
if ($LASTEXITCODE) { exit 125 }          # broken for another reason: skip
node C:\tmp\repro.mjs                    # exits 1 when the bug is there
exit $LASTEXITCODE
```

- Test for this exact bug, by its message or value. If the script says "bad" for every failure, it will find some other breakage.
- Reinstall dependencies and clear build output if either can influence the result.
- For a flaky bug run it many times within the script, and call it bad if it fails once. If it fails 1 time in 10, 30 runs are needed. A single wrong "good" sends the search into the wrong half.
- For speed: measure, and compare with a limit midway between the two known values.

Run the script on both ends by hand first. It must return 0 and 1.

## 3. Bisect

```powershell
cd ..\bisect-tmp
git bisect start <bad> <good>
git bisect run powershell -NoProfile -ExecutionPolicy Bypass -File C:/tmp/check.ps1
git bisect log > C:\tmp\bisect.log
git bisect reset
```

1,000 commits take about 10 steps. Options that save time:

- `git bisect start <bad> <good> -- src/render` looks only at commits that touch a path, if you're sure about it.
- `--first-parent` tests only merges on the main branch. Use it when single commits on branches don't build. It ends at a pull request.
- Many skips next to the culprit leave a range. Look at that range by hand.
- When looking for when something was *fixed*: `git bisect start --term-old=broken --term-new=fixed`, then mark with those words.

Without git, or with released versions only, do the same with version numbers: install the middle one, test, halve. For npm `npm view pkg time` lists dates. Browsers have `npx @puppeteer/browsers install chrome@<version>`, and Firefox has `mozregression`.

## 4. Confirm the commit

Test the commit found and its parent once more by hand. Then revert only that commit on top of the current state (`git revert --no-commit`) in the temporary worktree. If the bug disappears, it's proven.

Then read the diff and explain how it causes the symptom. Often the commit only exposed an older fault, for instance by changing timing or order. Fix the fault, not just the trigger. If the commit is large, halve it too: apply half of its files or hunks onto the parent, and test.

A merge commit as the result means that both sides are fine alone and conflict in meaning. Compare what each changed about the same function or assumption.

## Not the code

If the same commit works in one place and fails in another, or worked yesterday, compare the environments. List everything on both sides and diff it, instead of guessing:

| Layer | How to compare |
|---|---|
| Resolved dependencies | Lockfile. Without one, `npm ls --all`, `pip freeze`. Installing "the same" package.json a month later gives other versions |
| Runtime and tools | `node -v`, `python -VV`, compiler, and `Get-Command node -All` for several copies |
| Environment | `Get-ChildItem Env: \| Sort-Object Name`, with secrets masked |
| Settings and data | Config files, database content, feature flags, the logged-in user |
| System | Windows build, locale, time zone, screen scaling, line endings, case of file names |
| Outside | Expired certificate or token, changed API, a container tag such as `latest` that moved |
| Leftovers | Caches, `node_modules`, `target`, old processes. Try a fresh clone in a new folder |

Then move one difference at a time from the working side to the broken one, or half of them. Changing all at once fixes it, and leaves you not knowing why.

"It broke by itself at a certain time" means looking at clocks: certificates, tokens, licence dates, end of month, automatic updates (`Get-HotFix | Sort-Object InstalledOn`, browser version), and scheduled jobs.

To find a dependency among many updated at once, bisect the lockfile: take half of the changed packages back to the old version, test, and continue.

## Clean up and report

```powershell
cd <the user's repository>                    # a folder can't be removed from inside
git worktree remove --force ..\bisect-tmp     # refused without --force while the test revert is in it
```

Report the commit (hash, title, date), the mechanism in two sentences, the proof (parent good, commit bad, revert good), and the proposed fix. Name the author only if it's needed for a question. Don't revert on the user's branch unless they ask, as the commit probably had a purpose.
