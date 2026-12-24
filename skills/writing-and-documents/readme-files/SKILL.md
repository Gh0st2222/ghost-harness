---
name: readme-files
description: Write or fix a README so a stranger can tell what the project is and run it. Use for a repository's front page. For longer guides use technical-docs.
---

# A README that answers questions

Visitors decide in about twenty seconds. They ask in this order: what is it, does it fit my case, does it work, how do I start?

## Before writing

Read the manifest, the entry point, tests, CI and licence file. Install it in an empty folder and do the first example. Note every step you needed. What you had to work out yourself goes into the README.

Clarify who comes here: users of a library, people running an app, or colleagues joining the project. An internal project needs setup, commands and contacts, not a sales pitch.

## Order

```markdown
# tidycsv

Finds and repairs broken CSV files: wrong delimiters, mixed encodings, shifted rows.
Command line and Python library, for files up to a few gigabytes.

![Terminal: tidycsv reports 3 shifted rows and writes a repaired file](docs/demo.png)

## Install

    uv tool install tidycsv      # or: pip install tidycsv

Needs Python 3.11 or later. Tested on Windows, macOS and Linux.

## Use

    tidycsv fix orders.csv -o orders-clean.csv

    orders.csv: cp1252, delimiter ";", 48,210 rows
    fixed 3 shifted rows (lines 204, 9911, 30027)

## What it doesn't do
...
## Options   ## Development   ## Licence
```

1. **Name and one sentence:** what it does and for what, in words a stranger knows. Not "A blazing fast, modern toolkit". Test: does the sentence still make sense if you put another project's name in front? Then it says nothing.
2. **Picture or output,** if there's something to see. An up-to-date screenshot, or a real terminal output as text. A GIF only for a movement, under 5 MB and under 15 seconds.
3. **Install:** the shortest way, with requirements.
4. **First use:** an example that works by copying and does something useful. With its output.
5. **Limits:** what it can't do, when to take something else, state of the project. This creates more trust than any praise.
6. **More:** most frequent options, link to the docs.
7. **Development:** fetch, install, test, start. Exactly the commands that CI uses.
8. **Licence** in one line, matching the `LICENSE` file.

Leave out empty sections. For a small script three paragraphs are enough. Over about 200 lines, move the details to `docs/`. GitHub shows a table of contents by itself, so you needn't write one.

## Apps and services

Instead of "Use":

- What the parts are, in three lines or a small diagram
- Start locally in as few commands as possible, and what's then visible at which address
- Table of the configuration variables: name, meaning, default, required. Example values without real secrets
- Where it runs, how it's deployed, who's responsible, where logs are

## Details on GitHub

- Relative links and pictures (`docs/demo.png`) work on GitHub. On npm and PyPI they often don't, so there use absolute addresses.
- Light and dark picture:

```html
<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/logo-dark.svg">
  <img alt="tidycsv" src="docs/logo.svg" width="320">
</picture>
```

- Notes: `> [!NOTE]`, `> [!WARNING]`. One or two per page. Elsewhere they appear as an ordinary quotation.
- `<details><summary>Windows without Python</summary>` for rare cases. Leave an empty line after `summary`, or Markdown inside isn't rendered.
- Name the language of code blocks. No `$` before commands, since it gets copied too.
- Badges: at most those that someone uses to decide, such as version and CI state. Eight of them are noise.
- Scripts, styles and `class` are removed. Centring works only with `align="center"`.
- The file is found in the root, in `.github/` and in `docs/`. In `.github/` it wins over the others.

## Honesty

- Speed claims with the measurement: machine, data, command, comparison. Otherwise leave them out.
- No planned functions among the existing ones. A short separate list, if at all.
- Don't write "production ready" or "used by" unless the user confirms it.
- For a project that's no longer maintained, say so at the top, with a replacement.

## Improving an existing one

Keep tone, language and structure if they work. First correct what's wrong (commands, names, versions), then what's missing, then the order. Don't replace personal text with smooth text. Show the user what facts you changed and how you checked them.

## Check

1. Fresh clone in an empty folder, on Windows too if it's named as supported. Execute each command from top to bottom. Note where you needed something that isn't written there.
2. Cover everything below the first screen: is it clear what it is and for whom?
3. Every option, path, script name and version appears in the source: search for it.
4. Look at the rendered page, not the source: `gh markdown-preview` as an extension, or the editor's preview. Check pictures in dark mode as well.
5. Click the links.
6. If there's a package: `npm pack --dry-run` includes the README, `twine check dist/*` accepts the description.
