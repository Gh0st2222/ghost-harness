---
name: git-and-prs
description: Work safely with git and GitHub - branching, commits, merge conflicts, forks, issues and pull requests in any repository. Use before committing, pushing, rebasing or preparing a pull request.
---

# Git and pull requests

Commit, push and publish only when the user has asked for it. If they asked for a pull request, that includes the branch, commits and push it needs.

## Get oriented

Run these together at the start:

```powershell
git status --short --branch
git remote -v
git log --oneline -10
```

Now you know what's uncommitted, which remotes you have, and how commit messages look here. Then read `CONTRIBUTING.md` and the pull request template if they exist.

Work out which remote you may push to. In a fork, `origin` can be either the fork or the original project, so read the URL instead of trusting the name. Push to the user's fork or to a feature branch, and never straight to the default branch unless they say so.

## Protect existing work

Uncommitted changes you didn't make are the user's. Don't stash, reset, clean or check out over them. If you need a clean tree, add a worktree from the up-to-date base:

```powershell
git fetch <remote>
git worktree add ../<repo>-<topic> -b <topic> <remote>/<default-branch>
```

Remove the worktree when its work is merged or abandoned, after checking it holds nothing uncommitted.

## Commit

- One purpose per commit, described the way the project's log does it. The subject says what changes; the body says why, when that isn't obvious.
- Stage files by name and read `git diff --staged` before committing. This catches stray files, secrets, debug lines and line-ending noise.
- If a hook fails, fix the cause. Don't bypass it with `--no-verify`.
- Rewrite history only on your own branch that nobody else uses, with `--force-with-lease`, and with the user's agreement if it's already pushed.

## Conflicts

Understand both sides before choosing: `git log --merge -p <file>` shows the commits involved. Usually the right result contains both intentions, not one whole side. Afterwards search for leftover conflict markers, then build and test, since a merge can be free of conflicts and still broken.

## Pull requests

1. **Look for existing work.** Search open and recently closed pull requests and issues for the same topic. If one overlaps, tell the user before building a duplicate.
2. **Keep it to one topic.** A reviewer should be able to hold it in their head. Split independent changes into separate branches from the base, each building and passing on its own. If one depends on another, say so in the description.
3. **Run what CI runs,** at least for the parts you touched.
4. **Write the description for someone who knows nothing about your session.** Use the project's template. Otherwise cover the problem, what changed and why this way, how it was tested, and the linked issue. Tick only the boxes you really did.
5. **Show visual changes.** Take before and after screenshots from real builds, at the same size and with the same content, with the changed area marked. Open the published page afterwards and confirm the images load.
6. **Let the user try it first.** Unless they already told you to open it, give them a short way to test it, the title and the description, and publish when they agree.

After opening it, check that CI started and give the user the link. A pull request that is open is not merged, so describe it that way. For review comments, read the code before agreeing. Fix what's right, and explain politely where the comment is mistaken. Get the user's approval before posting replies in their name.

Close issues or other pull requests only if the user asked, and only when they're fully resolved or replaced.
