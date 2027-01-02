# Ghost - plan

A desktop agent for code, design and everyday work, built around DeepSeek V4.1 Flash on OpenCode Go. Everything that does work is Rust. The window is drawn by the WebView2 that ships with Windows, through Tauri, because rich text, diffs and page previews need a browser engine to look right.

## What the model and API require

Facts read from the live model list and the official docs on 23 December 2026.

| Fact | What Ghost does about it |
|---|---|
| Cached input costs 50 times less than new input ($0.003 against $0.15 per million), and only an exact prefix hits the cache | History is append-only. The system prompt and tool list are fixed when a session starts. Date, mode and git state travel inside the newest user message. |
| With tools, all earlier `reasoning_content` must be sent back, or the API returns 400 | Reasoning is stored with each message and always replayed. |
| Tool results may contain images, at most 1,024 tokens each, resized to about 1300x1300 pixels | Screenshots go straight into tool results, scaled to that size first. |
| Effort is `low`, `high` or `max` | One control in the composer. |
| Go wants an honest user agent and a stable `x-opencode-session` | Both are sent. |
| Price doubles on weekdays 01:00-04:00 and 06:00-10:00 UTC | The usage readout shows when that applies. |
| DeepSeek on Go needs the "Global" region switched on in the Console | The error message says exactly that. |

## Weak spots of the model, handled in code

Prompts help, but a harness can enforce.

- **Forgets limits after many steps.** Before a long turn that changed files may end, Ghost puts the original request back in front of the model once, for a last check.
- **Loops.** Repeating a call with the same result gets a warning the third time and stops the turn at the fifth.
- **Says "done" without checking.** Ghost knows which files changed after the last command or look. It asks once for a check, or for an honest statement that there wasn't one.
- **Edits that nearly match.** The edit tool tolerates differences in line endings, trailing space and indentation when the match is unique, and otherwise shows the closest text.
- **Broken tool arguments.** Slightly malformed JSON is repaired. If it can't be, the model gets a precise error.

## Best ideas taken from each app

| From | Idea |
|---|---|
| Claude | Skills, sub-agents, pinned to-do list, questions with options, rewind |
| Codex | Approval levels, review pane with diffs, steering a running turn |
| OpenCode | Plan and build modes, open model choice, undo through a shadow git repository |
| Antigravity | Several agents at once, its own browser with a live view, screenshots as evidence |
| Freebuff | Background computer control with a visible agent cursor |
| WorkBuddy | Memory that lasts between sessions, everyday office tasks |

## Structure

```
crates/ghost-core      agent loop, provider, tools, permissions, sessions, checkpoints, skills, MCP
crates/ghost-screen    window capture, UI Automation, background input, agent cursor
crates/ghost-browser   private browser over the DevTools protocol
crates/ghost-cli       the same agent in a terminal; also used for tests
app/src-tauri          desktop shell
app/ui                 the earlier window (Svelte 5, TypeScript)
crates/ghost-bridge    the engine as a program of its own, for the window in Blood
blood                  the new window (Blood)
```

## Computer control

The rule: the agent works in **one window you allowed**, and everything else doesn't exist for it.

1. **Seeing.** Only the attached window is captured (`PrintWindow`, then Windows Graphics Capture if the result is blank), so it works while other windows cover it. There is no full-screen capture at all. In the window list, titles of windows you haven't allowed are hidden, so "YouTube" never reaches the model.
2. **Allowing.** Attaching asks you, for once, for the session, or always for that app. On the hidden screen, programs from the project are allowed. An installed app still asks, because starting a mail program doesn't mean that Ghost may read the mail. Ghost's own window, password managers and security dialogs are never available.
3. **Acting.** UI Automation first, then messages posted to the window. Neither moves your pointer. A window that jumps forward, which mostly happens while an app starts, is put back and your focus returned. If an app needs real input, the agent has to ask, and Ghost waits for a pause in your typing, acts, and gives focus and pointer back.
4. **Knowing it worked.** Ghost compares the window before and after each action and tells the model when nothing changed.
5. **Staying out of the way.** If you use the attached window yourself, the agent waits. Ctrl+Alt+Esc stops it from anywhere.
6. **The cursor.** A small overlay window that sits just above the attached window in stacking order, so it never floats over your video. It moves on a curved path with natural speed, leans into the movement, leaves two fading afterimages, and pulses on a click.

**The hidden screen.** What the agent starts runs on a Windows desktop of its own (`desk.rs`), so it can't disturb the user at all. A thread sees one desktop only, so there is one pair of hands for each. Windows Graphics Capture doesn't work there, only `PrintWindow`, which leaves some graphics-heavy programs empty.

Web pages go through the private browser instead, where input is complete and nothing touches your screen.

## Permissions

| Mode | Files | Commands | Rest |
|---|---|---|---|
| Plan | read only | read-only ones | research allowed |
| Ask | asks | asks, except read-only ones | asks |
| Auto (default) | free inside the project | asks for risky ones: publish, delete, install, system changes | asks for new windows |
| Full | free | free, except wiping drives and the like | asks for new windows |

## Design

**Idea: foxfire.** The pale light that ghosts carry in folklore. Neutral graphite surfaces and one light color, used only where the agent is present: its cursor on your screen, the line it is working on, its caret as it writes. If something glows, the agent is there. Everything else stays quiet.

- Three panes: sessions, conversation, and a stage that shows what the agent is doing (changes, browser, screen, terminal).
- Hanken Grotesk for reading, Commit Mono for code and data. Under Blood the app around the chat is set in IBM Plex Mono and the name in Anton.
- Themes: Blood, which is where everybody starts, Graphite, Paper, and Glass with real window translucency. Blood keeps the same rule with one red: it marks where the agent is and what you can act on.
- Tool activity is one line per step that opens on click. Reading twelve files doesn't fill the screen.

## Second look at this plan

Problems found on rereading, and what changed:

1. *Too many tools confuse a small model and cost tokens.* The browser and the screen are one tool each with an `action`, instead of about twenty.
2. *Changing tools with the mode would break the cache.* The tool list stays the same in every mode. Permission checks do the limiting.
3. *Undo that only tracks the edit tool misses files changed by commands.* Checkpoints use a separate git repository outside the project, which sees everything and also works in folders that aren't repositories. It is skipped for drive roots and the home folder.
4. *Posting Ctrl+S to a background window fails, because apps ask the keyboard whether Ctrl is down.* Ghost shares input state with that window for a moment, as AutoHotkey does.
5. *A cursor that is always on top would cover the user's own work.* It is stacked relative to the target window.
6. *Driving Chrome in the background is unreliable; Cua's own notes say so.* That is why web work has its own browser.
7. *A plan file, artifacts, hooks, scheduling, cloud runs and plugins would each be half done.* They are left out of the first version. MCP covers extension.

## Order of work

Each step ends with a check.

1. Core and CLI: a scripted fake model completes a turn that reads, edits, runs and reports. Unit tests for editing, permissions and history.
2. Browser: opens a local page, clicks, types, returns a screenshot.
3. Screen: works in a covered window while the pointer and focus stay where they are, measured.
4. App: every view looked at in screenshots, in all themes, at small and large sizes.
5. Release build, size and memory measured, usage notes.

A run against the real model needs your API key, which only you should enter.

## Things learned while building

- The app is `ghost-app.exe` and the terminal version `ghost.exe`. Windows ignores capitals in file names, so `Ghost.exe` and `ghost.exe` would overwrite each other.
- A new shell waits for an answer to its first message. The interface has to listen before the shell starts, or the terminal can stay empty.
- An API key belongs to one service. The paid search belongs to OpenCode, so it is only asked with an OpenCode key.
- Services speak three formats: OpenAI's chat, OpenAI's Responses and Anthropic's Messages. The history is kept in one neutral form, and `wire/` turns it into each of them. What a model thought comes with a signature that only its own service accepts, so it is kept next to the text (`Native`) and left out after a change of the service.
- Many servers that copy OpenAI's format refuse a field or two. Ghost learns that from the error, leaves the field out and tries again, instead of keeping a list of exceptions.
- PowerShell from the Microsoft Store starts programs outside the job object they should belong to. Ghost therefore also follows the tree of processes, so that Stop really ends what a command started.
- GitHub goes through `gh`. Its sign-in, its rights and its limits are already right, and Ghost never holds a token. Comments and issues are written by strangers, so they go to the model as something to read, and posting needs the user's word.
- While the user sleeps, each round is a turn of its own, so it can be undone alone and the final check runs every time. The mode lives in `Meta.away` and is cleared on loading, so nothing starts to work by itself after a restart. `finish` belongs to every session's tools, because adding it later costs the whole cache once.
- One free search source isn't enough: DuckDuckGo shows a test for humans after a few quick questions. `search.rs` spaces them out, pauses a source that refuses, and joins several lists. The summaries of search results rarely hold the answer, so `web.rs` reads the pages and picks passages. `cargo run -p ghost-core --example search -- check` asks ten real questions with known answers.
- Edge signs new profiles in to the Windows account on its own. Ghost's browser and the tests switch that off.
- A snapshot covers the whole project, so restoring one also takes back what the user and other sessions did. Undo now builds a state from only the files the session changed (`undo.rs`).
- Git leaves `index.lock` behind when it is cut off, and every later snapshot then fails. An old lock is removed, and a failed snapshot is reported instead of an outdated one.
- A command that only looks can still show a secret. `secrets.rs` checks the text of a command and the files really there. Only a sandbox could stop a script that reads secrets itself.
- Grammars made for editors (tree-sitter) reject some valid TypeScript and Rust. The parsers `oxc` and `syn` decide there, and tree-sitter only finds the bracket that is most likely wrong. `examples/scan.rs` measures false alarms over real code.
- Only errors that are new since the start of the turn are reported. Otherwise the model starts to repair things nobody asked about.
- Type errors come from the project's own `tsserver`. That runs code from the project, so Plan and Ask leave it out. Language servers for other languages are left out: they are large, have to be installed and kept up to date, and couldn't be tested here. TypeScript 7 has no `tsserver.js`, so it gets the grammar check only.
- A type check may take longer than an edit should wait. After four seconds the answer comes with a later step, and at the end of a turn every edited file is looked at again, because an edit in one file can break another.
- Copies are Git worktrees in `.ghost\copies`. `git worktree remove` follows links to other folders and would empty them, for example a linked `node_modules`, so Ghost deletes the folder itself. It renames it first, which fails as a whole while a program still uses it.
- A merge is tried with `git merge-tree` first. A conflict then never touches the project.
- A background command that ends wakes the agent through an ordinary message from the app, so the history only grows and the cache stays valid. During a turn the news is added to the last tool result instead. Commands the user stopped, and ends the model has already seen, wake nobody. After 25 wake-ups without the user it stops, because a command that restarts itself could otherwise spend money all night.
- Pictures from the user are kept twice when they are large: the original as a file for the agent, and a smaller one for the model. When a conversation is condensed the pictures leave it, so the notes list their files.
- Condensing left only notes, and the agent then read its files again: over 59 times in one long session, 84% of its look-ups right after were in files it had just used. Now the agent names the parts it needs next, and the app adds their current content (`keep.rs`). Taking only what was used last would have covered about a third of those reads, because the files are large. What was used last still fills up to half of the room, in case it names nothing.
- Line numbers from an earlier look are moved along with every edit since. Files that usually hold secrets are never kept.
- Working notes (`notes.rs`) are advice, not a block. A fixed rule gets in the way as soon as the work changes. The model hardly ever thought of saving something by itself, once in 50 hours, so the app asks after each stage and before condensing whether there is something to note or to drop.
- Ghost Pro is metered on the gateway, not in the apps: the server reserves the worst case of a call inside one transaction with the three rolling windows, clamps `max_tokens` to what still fits, and settles on what the call really used. The apps never enforce a limit; they only show the server's usage as percentages (5 hours, week, month), never as a running bill: a Pro call records no client-side cost, so session spend, the sleeping budget and the spending totals only ever count the user's own services, and a session's name is written by the session's own model (a Pro session spends Pro, not the user's key).
- Pro subscriptions have no licence keys, so a second computer joins with a code from the first (pairing), and a lost computer is linked again by the owner with the admin CLI. The device token lives in Windows Credential Manager like any other service key, and the test harness's `GHOST_API_KEY` stands in for every service, so `pro_token` also asks that the Pro service is connected.
- A review makes more calls at once than a small plan allows (three reviewers, then a lead), so the shared provider waits for a free slot under the plan's `max_parallel` before a Pro call leaves; the gateway's 429 then never fires for a well-behaved app.
- The notes are part of the fixed system prompt. When somebody else changes them, the news comes with the next step, and after condensing the current list stands below the notes.
- Pictures in answers are loaded by the app, never by the page, and never from the web or another computer. A web address would tell its server that the answer was read, and opening a network path signs in there with the user's Windows account.
- Documents become text through the same numbered lines as any file. PDF pages as pictures come from Windows itself, so no PDF engine is shipped.
- A session continued from an earlier point takes no undo data along. Two sessions that could undo the same change would undo each other.
- A message sent during the work never breaks off the model's reply, and needs no choice between waiting and cutting in. A thought that ends in the middle is of little use to the model, and it starts to wonder what happened. The reply is finished, look-ups and file changes in it still run because undo covers them, and from the first other call on the message is read first. A running command gets five more seconds, then moves to the background instead of being lost, and calls after it are skipped. Helpers and open questions are left to finish.
- A new window takes the keyboard focus while it is being created. For the tests, position and "never active" are therefore set before the window exists. Anything later lets the user's typing land in the test.
- Clicks through UI Automation can move the real pointer in older apps, so those controls are driven by window messages.
- The installer is a small native program without a web view, because it has to run before WebView2 is there. Its controls are real Windows buttons that are only painted differently, so the keyboard and screen readers work. New files are laid out next to the old ones and swapped in by renaming. If one is in use, everything goes back.
- Windows only removes a notification again when it has a group as well as a tag.
- A notification may hold **Allow once** only if the whole request is readable in it. Otherwise someone allows a command whose end they never saw.
- The update compares the checksum GitHub publishes for the file. That finds a broken download, not a stolen GitHub account. That would need a signing key kept outside GitHub.
- With Windows Terminal as the standard terminal, a console that opens in a window of its own goes there, whatever desktop it was started on. Commands on the hidden screen therefore run without a console window, and `Start-Process` is wrapped so that console programs share it (`start-process.ps1`).
- OpenCode Go names a price of 0 for every reply, because the subscription covers it. Taken at its word, no limit ever counted. A price of nothing now means the list price.
- A run that takes days gets lost in one stage more easily than in one step. The road map (`road.rs`) books the time for each stage and speaks up at three times what the finished ones took.
- The system prompt and tools stay fixed in a session for the cache, but a new version of Ghost replaces them once (`Meta.made`). Otherwise long sessions would never learn of new tools.
- Before an update, the sessions that work are written to `paused.json`, right before the installer starts. The next start reads and deletes it. A Ghost that was simply closed leaves no such file, so nothing starts by itself.
- Notes that are rewritten again and again drift. In one session with 62 condensings, a remark by the user had become a "binding directive" to ignore reminders from the app. The app now puts the user's own words below the notes each time, taken from the history (`said.rs`), and the notes are only the model's own findings.
- A task list can grow for days while the goal stands still. The score (`score.rs`) is one number the model chooses itself. The app only measures it and names the fact, less often each time. A rule such as "no other work until it moves" would forbid the groundwork that a goal needs first.
- Without a score, and with a road map of one stage, nothing measured whether days of commits led anywhere. The pace (`pace.rs`) counts work and commits, and shows the model its last commits next to the user's own words. The final check quotes those words too, because the last message is often only a side request.
- Pushing is done by the app (`upload.rs`), not by the model. That needs no reminder, costs no tokens and can't be forgotten. It never forces, and it looks for secrets in every commit that isn't on the remote yet, because a key in an older commit goes out too. What the model can put right is told to the model, and only the rest to the user.
- A score's command runs again without asking, so it passes the same checks as any other command first, and one that can do damage is never taken.
- The second copy (`spare.rs`) never writes over the copy of another installation. After a broken drive, a new and empty Ghost would otherwise replace the only good copy with nothing. A failed copy stays visible, because one that stopped in silence is worse than none.
- Windows runs `.js`, `.bat` and other scripts on a double click. The agent may have written the file, so the app looks up the usual program and only opens what isn't run by it.
- A power cut can leave a chat file with zeros or half a line in it. Every line is therefore read on its own, a broken one is skipped, and `meta.json` has a second copy that is really flushed to the disk, because Windows may keep the rename and lose the content. If both are gone, they are rebuilt from the log. Flushing every line would cost far more writes, so that happens only at the end of a turn and for messages and summaries.
- Looking at a log every few seconds cost one long session about five hours in two days, because each look is a request of its own. `until` repeats the command inside one call, also one that asks a virtual machine.
- "Blocked" ended nights that had work left. Now the model has to name what only the user can do, and with open steps the app lets it rest and sends it on again.
- The hours (`hours.rs`) come from the times in the log, not from counters, so they also hold for old chats. Steps that ran side by side share the time that really passed.
- The page keeps only the newest part of a chat (`page.rs`). 40,000 entries made it use over 800 MB, and every new line took a quarter of a second. What the side pane needs from the rest comes as a short summary.
- Endless animations run in a few steps. A smooth one makes the graphics card draw the window sixty times a second as long as Ghost works.
- When the app itself takes over three seconds between a step and its result, it writes the parts of that time to `slow.jsonl` in its folder. No text from the chat goes in there.
- The window in Blood talks to a program of its own, `ghost-bridge.exe`, which takes the functions of the earlier window at build time (`build.rs`) instead of copying them. Both windows therefore always do the same.
- Blood builds console programs without an icon, and by default only for the processor at hand. `ghost-setup.exe --dress` and `BLOOD_CPU=generic` take care of both.
- Answers from the engine don't come back in the order of the questions. What needs the settings of a moment ago, such as the state of MCP servers, is asked once they are saved.
- A new window on a young language needs a way back: the earlier one opens by itself if the new one shows nothing within 15 seconds, with Shift, or from the settings.
- An agent that says its tests passed may be wrong, or may not have run them. The check of a team (`team.rs`) is therefore run by the app, on the agent's work together with what the others finished, and its exit code decides. One at a time, because a project often has only one test machine.
- A goal of many days can't be planned at once, and a team that brings its result only at the very end can lose all of it. So a team plans stages, saves each one in the project, and plans the tasks of the next when it begins.
- The orchestrator knows best what the work needs, so it may change the team, the check and the wording of the goal. What costs money, what the team may do and how many agents there may be stays with the user, each change can be undone, and the first words of the goal are never lost.
- Waiting for the user stops only the tasks that need them. A question that stops everything would cost a night of work.
- A chat of a week took 300 MB of memory, nearly all of it text that had been condensed long ago. What lies before the last condensing is kept light now (`history.rs`), and a whole entry is read from the log when somebody looks at it. The log itself stays complete.
