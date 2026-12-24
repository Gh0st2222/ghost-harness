---
name: technical-docs
description: Write guides, tutorials, reference pages, runbooks and decision records that work when followed. Use for product or developer documentation. For a repository's front page use readme-files.
---

# Documentation people can use

## Which kind of page?

Decide first, since mixed pages serve nobody.

| Kind | The reader wants | Form | Not in it |
|---|---|---|---|
| Tutorial | to learn by a first success | One path, everything works, visible result after each step | Choices, background, exceptions |
| Guide | to reach one goal | Steps for people who know the basics | Explaining every concept |
| Reference | to look up a detail | Complete, uniform, sorted | Instruction |
| Explanation | to understand why | Running text with context and alternatives | Steps |
| Runbook | to repair something at night | Symptom, command, expected output, way back | Theory |
| Decision record | to know later why | Situation, decision, consequences | Later changes |

If the user says "write docs for this", look at what's missing. Usually it's one guide for the most frequent task, and the reference for configuration.

## Getting the facts

Read the code, tests and the command's `--help`, not the old docs. Old docs show you the questions, but not the answers. For each statement you should be able to name the line that proves it. If the behaviour is odd, document it as it is, and tell the user.

Then do it: run every command from a clean state in a new folder, in the order written, and copy output from the real run. Shorten output with `...`, but never make it up. Mark what you couldn't run in the report to the user.

## Guide

```markdown
# Restore a backup

Restores one tenant's database to a chosen time. Takes about 10 minutes. The tenant is offline meanwhile.

You need: the role `db-admin`, and `pgbackrest` 2.50 or later.

1. Find the backup:

   `pgbackrest --stanza=main info`

   Note the label, for example `20260301-020003F`.
```

- The title is the goal in the reader's words, with a verb: "Restore a backup", not "Backup functionality".
- Requirements before step 1, not in step 6.
- One action per step, with command, then what one sees when it worked.
- The condition before the instruction: "If the disk is full, delete...". Otherwise it's been done already.
- Warnings directly before the dangerous step, with the consequence: "This deletes all rows written since the backup."
- Placeholders recognisable and explained once: `<tenant-id>`. Example values should look real, but use `example.com` and `203.0.113.7`. Never a real key.
- Commands in blocks that can be copied, without `$`, and output in a separate block. State the shell if it matters.
- At the end how to check the overall result, and how to undo it.

## Reference

Same order for every entry: name, type, default, required, meaning, example, error cases. For options a table. Longer explanations below it. Generate from code what can be generated (OpenAPI, TypeDoc, `--help`), and write the examples by hand. One tested example per entry helps more than three sentences.

State limits and units: "`timeout`: milliseconds, 0 to 600000, default 30000. 0 means no limit."

## Runbook

The reader is tired and in a hurry.

1. The alarm's exact name as the title
2. What do customers notice? How urgent?
3. Three commands to narrow it down, each with "if you see X, go to step 4"
4. The quickest way to limit the damage, *before* looking for the cause
5. Way back for every change
6. Whom to call after how long

Test it with someone who didn't build the system.

## Decision record

```markdown
# 12. Use Postgres as the job queue

2026-05-01, accepted

## Situation
Four job types, at most 50 a minute. No broker so far. Two people run everything.

## Decision
Jobs are in a table, taken with `FOR UPDATE SKIP LOCKED`.

## Considered
Redis: a second service with its own backup. SQS: ties us to one provider.

## Consequences
One less service. From about 1,000 jobs a second we must think again. Clean up weekly.
```

One page, one decision, numbered, in the repository. It isn't changed later but replaced by a new one that refers to it. Write down the disadvantages honestly, since that's the part that's needed later.

## Sentences

- Address the reader directly, in the present: "Run", not "The user should run" or "will be run".
- The important thing first. Reasons where they avoid a mistake.
- One term per thing. If it's "workspace" in the interface, it's never "project" in the text.
- Not "simply", "just", "obviously", "easy". It isn't for those who are looking it up.
- Headings that can be found by searching: include error messages word for word.
- Links say where they lead. Not "here".
- Pictures only where text doesn't work. They go out of date and can't be searched. Crop to the relevant part, with alternative text.
- No future: "soon", "currently" and "new" are false in a year.

## So that it stays right

- Next to the code, in the same pull request as the change.
- Versions and values in one place only, and refer to it elsewhere.
- Run examples as tests: Rust doc tests, Python `doctest`, or a script that collects code blocks and runs them.
- Check links in CI (`lychee`).
- Delete pages nobody needs. A wrong page is worse than none. Set redirects.

For a larger collection: a start page with the five most frequent tasks as links, not the structure of the software. Structure by tasks, reference separately.

## Check

1. Follow the page yourself in an empty folder, doing *only* what's written.
2. Take each code block, option and path, and look it up in the source with a search. No hit means wrong or invented.
3. Read only the headings: can you find your problem?
4. Think of three questions a new person would ask, and look for each on the page.
5. Delete each sentence that nobody would miss.
6. Render it: tables, nested lists, code in lists and links work.
