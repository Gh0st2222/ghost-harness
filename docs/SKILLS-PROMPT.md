# Task: write a library of 100 skills for Ghost

> Kept as a record of how the library began. It has since grown to 145 skills in 14 categories, listed in `skills\INDEX.md`, and `check.py` expects that number.

Ghost is a desktop coding and design agent on Windows 11. It runs DeepSeek V4.1 Flash, a fast and capable model that still makes avoidable mistakes. A skill is a short guide the model loads just before one kind of work. Your job is to write 100 of them that change how well the model does that work.

Work in `C:\Ghost Harness\skills`. Create it if it isn't there. Another agent is building the app in `C:\Ghost Harness`, so don't change anything outside `skills`.

Before you start, read `C:\Ghost Harness\AGENTS.md` and the seven existing guides in `C:\Ghost Harness\.agents\skills`: `debugging`, `interface-design`, `graphic-design`, `code-review`, `git-and-prs`, `long-tasks` and `research-and-writing`. They cover the general approach to their subjects and set the tone. Your skills go deeper into specific jobs. Don't repeat those guides, and don't reuse their names.

## How Ghost uses skills

This decides how you write them.

1. The model always sees an index with only the categories and skill names. It never sees all the skills at once.
2. When a task might need one, it searches or opens a category and sees one line per skill: the name and its `description`.
3. It loads the full `SKILL.md` of the one or few it picks.
4. It opens files in `references` or runs files in `scripts` only when `SKILL.md` tells it to.

So the name must make sense alone, the description must be enough to choose correctly, and each skill must work without any other skill being loaded.

## Folders and format

```
skills\
  INDEX.md
  check.py
  <category>\
    <skill-name>\
      SKILL.md
      references\   only when needed
      scripts\      only when needed
```

- Category and skill names are lowercase words joined by hyphens. A skill's folder name equals its `name`, and names are unique across the whole library.
- Name the job, as someone would ask for it: `postgres-slow-queries`, `svg-icon-sets`, `flaky-tests`. Avoid vague names such as `advanced-css`, `best-practices` or `database-expert`.

`SKILL.md` starts like this, with exactly these two fields:

```
---
name: postgres-slow-queries
description: Find and fix slow PostgreSQL queries by reading EXPLAIN plans, choosing indexes and rewriting. Use when a query, page or job on Postgres is slow.
---
```

- `description` is one line of at most 200 characters. It says what the skill does, then when to use it, with the words a user would really type. If a neighbouring skill could be confused with it, say what sets them apart.
- The body is normally 500 to 1,500 words. Go shorter when that covers it. Move long tables, syntax lists and rarely needed cases to `references`, and say in the body exactly when to open each file.
- Write UTF-8 without a BOM.

## What makes a skill worth having

The model already knows the textbook. A skill earns its place with what the model gets wrong or leaves out:

- **Decisions.** Which option to choose under which condition, with thresholds and a default. "It depends" without the deciding facts is useless.
- **Procedure.** The order that experienced people work in, including what to look at first and when to stop.
- **Traps.** Specific failures, what they look like, and the fix. Include outdated habits that models repeat from old training data, with the current way.
- **Exact things.** Commands, flags, values, formulas and short code that work as written.
- **Proof.** How to check that the result is right, with a concrete check and what a good and a bad outcome look like.

Test each paragraph by asking what the model would do differently after reading it. If the answer is nothing, delete the paragraph. If little is left, the skill shouldn't exist, so pick another subject.

These make a skill worthless, so leave them out:

- general advice such as "write clean code", "consider edge cases" or "follow best practices"
- introductions about why the subject matters, and closing summaries
- role play such as "You are a world-class expert"
- checklists of obvious points, emoji, and capital letters for emphasis
- the same template of headings forced onto every skill. Let the job decide the structure.
- one subject split into several thin skills, or one skill copied for another language with the words swapped
- invented facts, numbers, flags or library functions

Write in plain, direct sentences. Give the reason with a rule when it isn't obvious, because the model then handles cases the rule didn't foresee.

## Categories

Use these as the starting plan. The subjects are examples that show the level of detail, not a finished list. Change a category or move a few skills between them if you can say why it makes the library better, but keep the total at exactly 100.

| Category | Skills | Covers, for example |
|---|---|---|
| `code-craft` | 10 | refactoring code without tests, splitting a large file, designing a library's public API, error handling, concurrency and cancellation, caching and invalidation, parsing messy input, dates and time zones |
| `languages-and-frameworks` | 14 | the current idioms and traps of Rust, TypeScript, Python, C#, Go, modern C++, React, Svelte 5, Next.js, Node services, Tauri, PowerShell |
| `testing` | 9 | choosing what to test, flaky tests, browser tests, snapshot tests, property tests, test data, mocking at the right boundary, tests for untested code |
| `diagnosis-and-speed` | 9 | profiling a slow program, memory leaks, deadlocks and races, reading crash dumps, slow builds, slow page loads, finding the commit that broke something |
| `data-and-databases` | 8 | schema design, safe migrations on live data, slow queries, SQLite in apps, CSV and Excel cleaning, data pipelines that can be rerun |
| `security` | 7 | sign-in and sessions, permission checks, handling secrets, dependency risk, uploads, untrusted input, reviewing an app's threats. Defensive work only. |
| `delivery` | 8 | CI pipelines, Docker images, release and versioning, dependency upgrades, logging and metrics, configuration, rollbacks, monorepos |
| `windows-and-desktop` | 8 | Win32 windows and DPI, installers and signing, tray apps, background services, file locks and paths, automating Office, packaging apps |
| `web-interface` | 11 | layout that survives real content, forms, tables with much data, accessibility, motion, dark themes, design tokens, charts, landing pages, empty and error states |
| `graphic-design` | 11 | logos, icon sets, SVG by hand, type pairing, colour systems, posters, social images, print files, image generation with code, photo treatment, brand sheets |
| `writing-and-documents` | 5 | technical documentation, READMEs, spreadsheets with formulas, slides, clear summaries of long sources |

## How to work

1. **Plan the list.** Write `INDEX.md` with all 100 names and descriptions, by category. Then read it as a critic. For every pair that could answer the same request, merge or sharpen them. Replace anything vague, trendy or rarely needed. Do this before you write any body.
2. **Write three samples** from different categories. Compare each with the section on what makes a skill worth having, and fix your approach before going on.
3. **Write one category at a time.** Look up anything that depends on a version in the official documentation, and state the version you checked. Don't rely on memory for flags, function names, limits or defaults. Write everything in your own words, and don't copy text from other skill collections or articles.
4. **Run what can be run.** Execute commands, scripts and code samples where the tools are installed. Work in a temporary folder and delete it afterwards. Don't install system-wide software. If something couldn't be run, keep a list of it for the report.
5. **Review each finished category** in a separate pass. Pick two realistic requests per skill, one where it should be chosen and one near miss where it shouldn't, and check that the description alone decides both correctly. Then cut the body.
6. **Check the format.** Write `check.py` using only Python's standard library. It confirms that there are exactly 100 skills, names match folders and are unique, the front matter has only the two fields, descriptions fit in 200 characters, every file mentioned in a skill exists, no reserved name is used, and `INDEX.md` agrees with the folders. It also lists paragraphs that appear in more than one skill. Run it after each category, and fix what it finds.

If you run out of room in this conversation, finish the current category, mark in `INDEX.md` what is done, and say where to continue. Never fill the count with weak skills. If you can't find 100 that meet the bar, deliver fewer and say so.

## When you're done

Report briefly:

- the number of skills per category and the output of `check.py`
- what you couldn't run or verify, by skill name
- the five skills you trust least, and why
