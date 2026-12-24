---
name: long-tasks
description: Plan and carry through large work without losing track - multi-part features, migrations, big refactors, work across several sessions, and handoffs. Use when a task has many steps or may outlast the current conversation.
---

# Long tasks

Long work goes wrong in predictable ways: early requirements are forgotten, half-finished parts pile up, and the end report claims more than was done. A small written plan prevents most of it.

## Plan

Read enough code to know where the changes go, then write:

- **Goal:** what the user will be able to do at the end, in a sentence or two.
- **Limits:** every constraint from the request, in the user's own words.
- **Steps:** in order, each with the check that shows it's done. "Settings persist after a restart" is a check. "Work on settings" isn't.
- **Unknowns:** whatever could overturn the plan. Test these first, with a small experiment, while changing course is still cheap.

Show the plan and wait if the user asked for one, or if it commits them to something hard to reverse, such as a data format, a new dependency or a large restructure. Otherwise start.

Prefer steps that each leave the project working. A thin version that runs from end to end, widened step by step, is safer than finished layers that first meet on the last day.

## Work

- Finish and check one step before starting the next. Later steps are built on it.
- Update the plan when reality disagrees with it, and tell the user if the goal, scope or cost changes.
- When the user adds or corrects something midway, put it in the plan straight away, so it survives as the conversation grows.
- Every few steps, reread the goal and limits and compare them with what you've built.
- Put side discoveries in a "later" list instead of following them now.
- For the same edit in many places, get the full list by searching, do one completely, check it, then do the rest. Count at the end, and compare with the list.

## Keep notes that survive

If the work may continue in another session, or the conversation is getting long, keep a `HANDOFF.md` where the user keeps such notes, or in the project root. Leave it out of commits. Rewrite it as things change instead of adding to the end, and keep it to about a page:

```markdown
# <task> - updated <date and time>

## Goal and limits
## State now
What works and how it was checked. Branch and last commit. What isn't committed.
## Next step
The very next action, concrete enough to start without asking.
## Decisions
Choice - reason. Include approaches that failed and why, so nobody repeats them.
## Commands
The exact build, test and run commands that worked.
## Waiting on the user
```

Write it for someone who has only this file: full paths, real names, and no shorthand from the conversation. Leave out what git already records, and never include secrets.

When you pick up from such a file, check its claims before building on them. Run `git status`, `git log -5` and the main test, because things may have changed since it was written.

## Finish

Go through the original request line by line, not through your plan, since the plan may have dropped something. For each point, name the evidence that it's done. Run the full check once on the final state, and clean up scratch files, worktrees and background processes.

Then report what's done, what isn't, and what the user has to decide. "Six of the eight screens are converted; these two still use the old theme" is a good report. Calling that finished isn't.
