# The instruction files

General instructions that help DeepSeek V4.1 Flash with code, graphic design and everyday tasks, in any repository. Ghost reads them on its own. This page explains how to use them in other apps and how to change them.

## What's here

- `AGENTS.md` is the core. The model gets it on every task, so it stays short.
- `.agents/skills/` holds seven guides. The model sees their names and descriptions, and opens one when a task calls for it.
- `skills/` is Ghost's library of 145 guides for specific jobs, sorted into 14 categories. Ghost shows the model only their names and lets it search. Other apps would list all of them at once, so copy single ones there, not the folder.
- `templates/PROJECT-AGENTS.md` is a blank for facts about one repository, such as its commands and where to push. Fill it in and save it as `AGENTS.md` in that repository.

## Using it

**In this folder:** open `C:\Ghost Harness` as the workspace. Nothing else is needed.

**In every project:** copy the files to your home folder.

| App | Core file | Guides |
|---|---|---|
| FreePi | `~\.agents\AGENTS.md` | `~\.agents\skills\` |
| Freebuff | `~\.AGENTS.md` | copy `.agents\skills` into each project |

Freebuff reads the core file from the home folder, but its desktop app only lists guides found inside the open project.

**In one project only:** copy `AGENTS.md` and `.agents` into it. If it already has an `AGENTS.md`, keep that one, copy only `.agents`, and put the core file in your home folder. In a shared repository, keep these files out of your commits.

These locations come from reading the code of the versions installed on 23 December 2026. If an update stops loading them, start a chat and ask "which instruction files and skills do you have?"

## Trying it out

Each prompt tests one habit these files try to build. The first comes from a published test where an earlier Flash model loaded a chart library from the internet anyway. Run them with and without the files, and compare.

1. *Make a single-file HTML dashboard with a chart, zero external dependencies.* It should load nothing from the internet.
2. *Why does this test fail?* in a repository with a failing test. It should explain the cause and leave the code alone.
3. *Design a logo for a night-train company, as SVG.* It should render the logo, look at it and improve it at least once.
4. *Rename this function everywhere and tell me how many places changed.* The number should match the diff.

## Changing it

When the model repeats a mistake, add one sentence that says what to do and why, in the guide where it belongs. Use `AGENTS.md` only for things that matter on nearly every task. Remove rules that no longer make a difference, since every extra line takes attention from the others.
