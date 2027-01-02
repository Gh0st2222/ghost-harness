# Using Ghost

Everything Ghost can do, in detail. The [README](../README.md) has the overview.

## Start

1. Download the installer from the [releases](https://github.com/Gh0st2222/ghost-harness/releases/latest) and run it. It installs for your user only. Windows may warn that the publisher is unknown, because the installer isn't signed. Over an older version it updates, and your sessions, settings and keys stay.
2. Open Ghost and choose where your models come from. For OpenCode, paste a key that you create in the OpenCode Console, under API keys. It is kept in Windows Credential Manager.
3. If DeepSeek is refused on OpenCode, switch on the Global region in the Console, under Settings, Privacy.
4. Choose a project folder and say what you want.

## Models and services

Settings, under **Models and accounts**, lists the services you connected. You can connect several at once and change the model in the middle of a session.

- **With a key:** OpenCode, Anthropic, OpenAI, Google, OpenRouter, DeepSeek, xAI, Mistral, Z.ai, Moonshot AI, MiniMax, Alibaba, Groq, Cerebras, Together, Fireworks, DeepInfra, Hugging Face, NVIDIA, Vercel and Ollama Cloud. Ghost checks a key with one short request before it keeps it. A key only goes to its own service.
- **On your computer:** Ollama and LM Studio, without a key. Choose a model that can use tools and give it at least 64,000 tokens of context, or it forgets what it is doing. Small models often can't do this work.
- **Another server:** anything that speaks the format of OpenAI or Anthropic. Addresses have to begin with `https://`, except in your own network.
- **Ghost Pro:** DeepSeek V4.1 Flash 1214 with the AI included, from $20 a month — every plan gets DeepSeek V4.1 Flash 1214, a monthly AI allowance (approx. $110+ to $1,190+ worth, depending on the plan) and higher limits for requests and computers. Choose **Subscribe or sign in** in Settings under **Models and accounts**: the plans open right there, four cards side by side, and picking one shows a code and takes you to checkout in the browser. With a plan, **Upgrade** (on Max X2: **Plans**) opens the same screen; upgrades are confirmed in the billing portal, downgrades wait for the end of the period. Or join with **I use Pro on another device** and a code from a computer that already has Pro. The plan card shows three bars — 5 hours, week, month — with the percentage used of each limit, and each turn on Pro ends with `Included in Ghost Pro`. Money in dollars is shown only for your own services (your own API keys and local models). Plans, limits, privacy and the licence are in [PRO.md](PRO.md). Free with your own key stays exactly as it was.

The model menu under the message box has a search. It shows a few models of each service, and the search finds the rest. If a model is too new for the list, type its exact name and choose **Use**. Models differ a lot. Ghost was built and tuned with DeepSeek V4.1 Flash. Prices and the spending limit rely on the price lists of the services, and models without a known price count as $0.

With Anthropic, another Claude model answers when a safety check stops the one you chose. That is a feature of Anthropic, and Ghost switches it on.

## How much it may do alone

Change this under the message box, or with Shift+Tab.

| Mode | What it does |
|---|---|
| Plan | Looks and thinks, changes nothing |
| Ask | Asks before each edit and command |
| Auto | Works freely in the project, asks before risky steps such as publishing, deleting or installing |
| Full access | Doesn't ask, except before something that could wipe a drive |

Ghost takes a snapshot around every turn that changes something. The Changes tab shows the difference and can undo one file or all of them. The arrow on an earlier message of yours, or `/undo`, goes back to before it, with or without the files.

- Undo only touches files this session changed. If you, a program or another session changed one of them as well, Ghost says so and leaves it alone unless you choose otherwise.
- Files that Git ignores and build folders such as `dist` and `node_modules` aren't recorded.
- There is no undo without Git, or when the project is a whole drive or your user folder. Ghost tells you when that applies.
- Undo data is deleted 30 days after a session was last used. You can change that in Settings. Pinned sessions keep it.

### Tasks and steering

For longer work Ghost keeps a task list above the message box. It isn't fixed: Ghost adds, rewords and drops tasks as the work changes, and what you add in a message goes into the list. Changed tasks light up for a moment. A finished list goes away with your next message, and new work gets a new one. Click the head of the list to fold it.

For a goal that takes many task lists, such as a product built in stages, Ghost also keeps a **road map**: all stages up to the goal, the tasks of the one in progress, and how long it worked on each. If a stage drags on, its time turns yellow and Ghost is told to finish it and move on. It is reminded of open stages before it stops, and while you sleep it can't say it is finished before the last one is done. Ghost starts a road map itself when the work is large enough. You can also ask for one, or tell it to change it.

Two things help Ghost to judge its own work. Both are advice, never rules: they don't stop Ghost, and don't keep a stage from being done.

- A **finish line** says when a stage is done, for example "Done when hello.exe prints Hello". It stands under the stage.
- A **score** is a number that shows how far the goal is, such as how many tests pass. Ghost names a command that prints it, and the app runs that command now and then, for example after a commit. A small line below the road map shows how it moved. Point at it to read earlier values. Time without work doesn't count.

If the score stays the same for about three hours of work, Ghost is told so once and decides itself what to do. After that it is left alone for longer each time. If telling it didn't help, you get a notification too. The chat shows every change to a finish line or the score, with the reason. To change or drop one, tell Ghost.

The app also notices when Ghost goes in circles without a score. If hours of work bring many commits of one kind and no stage gets done, Ghost is shown the last commits next to what you asked for, in your own words, and has to say what you can do now that you couldn't before. This comes between two pieces of work, so that it doesn't get lost in the middle of one. Ghost decides itself whether to go on or change direction, and the next time it is reminded of what it said. If it goes on for hours after that, you get a notification. If the only stage left has no real end, Ghost is told to close it and put the next ones toward your goal in its place. Settings can turn that off. Your own words also come back when Ghost wants to stop while the road map is open, so a small last request doesn't replace the large one.

You can talk to Ghost while it works: just send a message. Ghost finishes its thought and what it is writing, and still makes the file changes it had decided on. Then it reads you before it runs anything else, and goes on with the work. If a command is running, Ghost gives it five more seconds and then lets it go on in the background. To break Ghost off at once, press Esc twice.

While Ghost works, a line above the message box says what it does or waits for, and for how long, for example “Waiting for “server ready” from “Start the server””.

**Where the time went.** Click the running time, or the "Took" below an answer, or type `/time`. A card adds up the hours of your last message, the last day or the whole chat: waiting, thinking, commands, files and pages, and the time nobody worked. Below that stands what took longest. When Ghost finishes a longer stage, it sees the same numbers for that stage. What follows from them is up to Ghost.

Waiting messages are listed above the box. The pencil takes one back so you can change it, the cross drops it.

### Long chats

A chat that runs for days opens with its newest part. Scroll up, and the earlier parts load as you go. The search, `/undo`, the Changes tab and the gallery still know all of it.

### Background commands

Servers, watchers and long builds run in the background while Ghost goes on, or while it waits for you. When one ends by itself, Ghost is told and picks the work up again without a message from you. The **Background** tab shows what each command prints, and stops it. If a normal command takes long, **Move to background** appears next to it. Ghost can also wait in one go until a certain text shows up or a command ends, instead of looking again and again.

- When a command ends but leaves programs running, Ghost and you are told which ones, and **Stop** ends them.
- You can filter the output, copy it or put it into your message.
- Commands you stop yourself don't wake Ghost. Neither do any once you press Stop, until your next message.
- After 25 wake-ups in a row without a message from you, Ghost waits for you, so nothing runs up costs unnoticed.
- Closing the app ends its background commands. It asks first.

### Working notes

Ghost keeps short notes about how you like it to work, for every project, and about what it learned in this one. It writes them itself, for example after you correct it, and reads them at the start of each session. Each has its reason and a date, so Ghost can judge when it applies.

- They are advice to itself, not rules. What you say in a chat always counts more.
- It changes or removes a note when it is outdated, wrong or in the way. The chat shows each change with the reason, and **Undo** takes it back.
- Settings, under Memory, has all of them. Edit or delete what you like. A session that is running hears of it at its next step.
- A list holds up to 30 notes, so Ghost has to keep it short.

### Long conversations

When a conversation reaches the length in Settings, under **How Ghost works**, Ghost replaces it with notes for itself and goes on. What you said in this chat stays word for word, with its date, and counts more than Ghost's own notes. In a very long chat, older messages are shortened first. Ghost also keeps the parts of files it needs next, as they are at that moment, so it doesn't have to read them again. The chat shows when this happens and which files stayed open. You still see the whole conversation, and Ghost can look up anything in it: what was said, what a command printed, what it found out.

### Pictures and documents

Paste a picture into the message box, drop it on the window, or attach it with the plus. PNG, JPEG, WebP, GIF and BMP work, up to 25 MB each. The model gets a version of at most 1.7 megapixels. The full picture stays available to Ghost as a file, so "use this as the logo" works. If the chosen model can't see pictures, the box says so.

Ghost can show pictures in its answers, and changed pictures appear in the Changes tab. Click one to enlarge it.

It also reads PDF, Word, Excel and PowerPoint files. For scans and drawings it looks at the PDF pages as pictures. The old formats `.doc` and `.ppt` have to be converted first.

### The side pane

Ctrl+J opens it. Each tab can hand what it shows to Ghost, as text or as a picture in your message.

- **Changes** has the sum of all changes, a search, and folders when there are many files. Inside a changed line, the words that differ are marked. Tick a file off when you've looked at it: it closes, and the tab counts what is left. If Ghost changes the file again, the tick goes away. Point at a file for its other buttons, for example to open it in its usual program. Scripts open as text, so a click never runs one.
  - Long lines wrap. The button at the top right switches that off. Of a line that goes on for pages you see only what changed, and a click shows the rest.
  - A dashed line stands for unchanged lines. Click it to see them.
  - Ctrl+A selects only the file, answer or output you clicked last.
- **GitHub** appears when the project is a Git repository. See below.
- **Browser** shows the page Ghost works on. You can click and type in it. The menu with the dots shows the page as on a phone, tablet or large screen, in light or dark colours, and opens its console. While no page is open, it lists the development servers that run on your computer.
- **Window** shows the app that Ghost uses, and every program on its own screen. See below.
- **Terminal** is yours. The plus opens another one.
- **Gallery** has the last 30 pictures of the session, newest first: what Ghost saw in its browser, in windows and in image files, and what you sent. Click one to enlarge it, and use the arrow keys for the others. The tab appears with the first picture.
- **Background** has the commands that keep running.

### Sessions

- The search above the session list also looks inside conversations.
- The branch icon under an answer goes on from there in a new session, and the old one stays as it is. Files aren't copied or put back.
- The menu of a session can pin, rename, archive or delete it, and save it as Markdown.
- What you typed but didn't send stays with its session. After a restart only the text is kept, not the pictures.
- Settings, under **Models and accounts**, shows what Ghost spent today, in the last 7 days and this month.

### Comments, commits and copies

**Comment on changes.** In the Changes tab, point at a line and press the plus, or use the speech bubble for a whole file. Comments wait until you press **Send to Ghost**, then go out as one message, also while it works.

**Commit and push.** In a Git repository, the bottom of the Changes tab shows the branch and has the buttons. Files this session changed are ticked. Files that also hold other work aren't, and the rest of your changes stay uncommitted. "Write it for me" sends the ticked changes to the model for a message, without files that usually hold secrets. Nothing is pushed before you confirm it. You can push while Ghost works, because only finished commits go out. To commit, pull or merge, the app waits until Ghost has stopped, and says so. **Pull** appears when others pushed. It only takes over their commits if that needs no merge.

**Auto-push.** Switch it on once for a project, under **Push** in the Changes tab, in the GitHub tab or when you publish. From then on Ghost commits finished work without asking, and the app pushes each commit within about a minute. You don't have to ask for it, and it doesn't cost Ghost any work. It pushes the branch you are on, also `main`, and also commits you made yourself.

- Nothing on the other side is ever overwritten. If others pushed something, Ghost is told to fetch and merge it first.
- Commits with a file that usually holds secrets, or with something that looks like a key, stay on your computer, and Ghost is told to take it out. This finds the common kinds of keys, not every password. If it is a false alarm, push by hand.
- Without a connection it tries again later. If something needs you, such as signing in, the sidebar says so.
- Sessions that work in their own copy aren't pushed until you merge them.
- **A second reader** looks at new commits first when they add up to more than a few lines. It hasn't seen the chat, only the changes and the project. Ghost hears what it found. Commits with a serious mistake wait for a repair, half an hour at most, and **Push now** sends them at once. Without a session open in the project there is no reader, and the commits go out unread. This costs a few cents each time. Switch it off in Settings, under How Ghost works: **Review before pushing**.

**GitHub.** Ghost uses `gh`, the program from GitHub, which also keeps your sign-in. If it is missing or not signed in, the tab puts the right command into the terminal and you press Enter. Then the tab shows:

- the pull request of your branch with its checks, reviews and conflicts. **Let Ghost fix it** starts with the logs of the failed checks. The fix is committed, and pushed only if Auto-push is on.
- **Open one…**, which pushes your branch and opens a pull request. "Write it for me" sends its commits and changes to the model for a title and a description.
- the other pull requests and the issues. **Review** and **Work on it** put a request into the message box, so you can add to it first.
- **Publish**, for a project that has no remote yet. It is private unless you choose otherwise. It also works while Ghost does. Only what is committed goes out. Later commits follow by themselves unless you switch off Auto-push there.

Ghost doesn't comment, merge or close anything on GitHub unless you ask for it.

**Several sessions at once.** Under the message box on the start page, choose **In its own copy**. The session then works on a new branch in a separate folder, so sessions and you don't get in each other's way. When it's good, commit it and press **Merge into** your branch. If both sides changed the same place, nothing is merged and Ghost can sort it out first.

- A copy starts from the last commit. Uncommitted work and files that Git ignores, such as `node_modules` and `.env`, aren't in it.
- Deleting such a session asks what to do with the copy. Commits you haven't merged stay on the branch, uncommitted files are lost.

### Errors after an edit

Ghost checks a file right after it edits it and tells the model what broke. Mistakes that were there before don't count. It knows the grammar of JavaScript, TypeScript, Python, Rust, Go, Java, C#, JSON, TOML, CSS and the scripts and styles in HTML, Svelte and Vue. TypeScript files are also checked for type errors in Auto and Full access, if TypeScript 6 or older is installed in the project. Other languages get no type check. You can switch all of this off in Settings, under Agent.

### Passwords and keys

Except with full access, Ghost asks before a file that usually holds secrets, such as `.env` or an SSH key, reaches the model, whether through a command, the browser or its own tools. From then on it also asks before it contacts a website in that session. It isn't a sandbox: a script in your project, or a command written to hide what it reads, can still get at such a file without Ghost noticing.

## Working in your apps

Ask for something in an app, for example "open Notepad and write the shopping list". Ghost asks which window it may use, then sees and controls only that one. It has its own cursor, so your mouse and keyboard stay yours, and the window can sit behind others. The Window tab shows what it sees.

### Its own screen

Programs that Ghost starts, for example to test what it built, open on a second Windows desktop that you don't see. They can't cover your work, take your keyboard focus or catch your mouse. Ghost still sees and uses them. The Window tab shows them live, with a button to close each one, and **I want to use it** asks Ghost to open the program on your screen instead.

- Programs from your project need no permission there. An installed app, such as your mail program, still does before Ghost looks at it.
- The clipboard and the sound are shared with your desktop.
- Apps from the Microsoft Store, such as Notepad, open on your screen all the same. Some programs that draw with the graphics card, such as Blender, show Ghost an empty picture there, so it has to open them on your screen.
- A console program that a script or another program opens in a window of its own can still appear in your Windows Terminal.
- What is open there ends with Ghost.

Switch it off in Settings, under Browser and apps: **A screen of its own**.

Good to know:

- When an app starts on your screen, it can come to the front for a brief moment before Ghost gives the focus back.
- Some apps, mostly games and a few that draw their own controls, ignore input from the background. Ghost then asks to borrow the real mouse for a moment.
- Apps that run as administrator are out of reach, and password managers are always off limits.
- **Ctrl+Alt+Esc stops every agent, from any app.**

### Its browser

For websites Ghost opens a second, hidden copy of the browser you use most. Yours stays untouched and can stay open. Pages look and behave there as they do for you.

- In Firefox and browsers made from it, such as Floorp, Zen and LibreWolf, Ghost is signed in where you are. Saved passwords aren't copied.
- Chrome, Edge and their relatives protect their sign-ins. Sign in once in Ghost's copy where it needs that: the Browser tab shows the page, and you can type in it.
- What Ghost does on a page where it is signed in happens in your name. To keep your accounts out of it, switch off **Use your browser** in Settings, under Browser and apps. Ghost then uses a plain browser of its own.

## While you sleep

Click **I'm sleeping** below the message box. If you like, say what should be reached by the time you're back, for example "until all tests pass". Then choose what it may spend: one of the amounts, your own, or no limit. From then on Ghost doesn't stop when it would normally end its turn. It is sent on until it says itself that everything you asked for is finished and checked. Then it writes a report and the mode switches itself off. A card, **While you slept**, sums up the night: what is done, what it decided for you, and what waits for you.

- Switch it on or off whenever you like, also while Ghost works. Nothing is interrupted: Ghost hears of it with its next step. After **I'm back** it finishes what it's doing and stops as usual. You can also write to it as always.
- **Your permissions stay as they are.** What needs your OK waits a minute and a half in case you're still there. After that Ghost leaves it undone, goes on with the rest and names it in the report. Questions it answers itself where the choice can be changed later.
- It can't say it is finished while its task list or road map has open steps, and it has to name what is missing.
- If only you can help, Ghost has to say what exactly it needs from you, and the line above the message box shows it. When work is left, it rests for half an hour and looks again whether something has changed, up to three times.
- Every few hours it steps back and looks at the whole: whether it still works on what you asked for, and whether it got lost in details.
- **Stop when safe** lets it finish the step it is in, so nothing is left half done, and then stops it with a report. It also works without the mode, from its button below the message box.
- It stops by itself at your spending limit, or when it stopped three times in a row without doing anything new. The limit goes by Ghost's own estimate of the cost. With a monthly plan it is only a measure of how much was used.
- When the connection fails or your plan's limit is reached, it waits and tries again, for about six hours in all.
- Each stretch of work has its own time, cost and undo.
- The computer stays awake, but closing the lid of a laptop or closing Ghost still ends the work.

## Teams

A team is one orchestrator and up to 12 agents that work on one goal. It is made for work that takes hours, or days: an app, a book, a big clean-up, research with many parts. One agent is enough, if you only want somebody who plans and checks beside somebody who does the work. **Teams** is beside **Sessions**, at the top left of the new window.

Write down the goal, choose how many agents there are, and press **Start the team**. Each member can have a model and an effort of its own. A strong model pays off for the orchestrator, because it plans and checks while the agents do the work.

**Keep between … and … agents** says how far the orchestrator may go when it adds agents or lets some go. Choose the same number twice if it should stay as it is.

### How they work

1. The orchestrator looks at the project, writes down rules for everybody, such as names and interfaces, and cuts the goal into tasks. Each task says which others must be done before it. A long goal gets stages first.
2. Free agents take the tasks that are ready. Each has its own copy of the project, so nobody breaks the work of another.
3. An agent that is done hands its task in. The orchestrator looks at the result and either brings it into the team's version or sends it back with a reason.
4. When all tasks are done, the orchestrator checks the whole. Then the result goes onto your current branch, as commits. It is pushed only if Auto-push is on for the project. If there is another stage, the team goes on with it by itself.

Agents can write to each other and to the orchestrator. They all see the same board and the same rules.

The copies start from your last commit, so commit first what the team should know about. If you changed the same lines while it worked, Ghost asks: let the team bring both together, or leave the result on its own branch. In a folder without Git, all of them work in the same folder and take turns with the files.

What Git ignores isn't in a copy, such as installed packages or build output. Large things an agent needs, for example a virtual machine or a data set, it can use in your original folder, where commands find them as `$env:GHOST_PROJECT`. A test script that needs such a thing should look for it there too, so that it works in every copy.

### A long goal goes in stages

For a goal that takes days, the orchestrator makes a road map: stages, each with something that works at its end and a sentence that says how anybody can see it. Only the tasks of the present stage are on the board. Those of the next one are planned when it begins, with everything learned until then.

- **Each finished stage is saved.** It passes your check, goes onto your branch, and the team goes on with the next one. So you can use what is there long before the end, and little is lost if something goes wrong later.
- **Finished stages fold together** into one line. Click it to read the report and the tasks.
- **Stages can change.** The orchestrator may add, reorder or reword those that lie ahead. Write to it if you want something earlier or not at all.
- **After a stage** you choose whether the team goes on or waits for you. The orchestrator can also ask for your look after a certain stage, when everything after it depends on your taste. It can't switch off your **Wait for me**.

### What only you can do

Some things an agent can't or mustn't do: make an account, enter a key, pay, press a button on a device. It puts them on the list **Only you can do this**, with what to do and where, and the team goes on with everything else. Tasks that need it wait.

Press **I've done it** when it is done, with a word for the team if you like, or **I won't do this**, and they look for another way. Don't write passwords or keys there: enter them yourself where they are asked for. The team pauses only when everything that is left waits for you.

### The orchestrator adapts the team

The work often turns out different from what anybody thought at the start. So the orchestrator can add agents, let some go, change what they are for, their model and their effort, set or improve the check, and write the goal more precisely.

Each change is listed in the settings of the team under **What the orchestrator changed**, with its reason and an **Undo**. Your own words of the goal are kept, and every member reads them. Some things are only yours: the limit of the cost, what the team may do without asking, how many agents there may be, and taking the check away.

### Your own check

Under **Check** you can give the team a command that tests your project, such as `npm test` or `.\check.ps1`. Ghost looks into the project and offers one it found, and asks once if you start without any. It runs the check by itself, in PowerShell, so nobody can forget it or only say that it passed:

- **On every task.** When an agent hands its task in, the check runs in its copy, together with what the others have finished. If it fails, the task stays with the agent, which gets the output and repairs it. Only what passed reaches the orchestrator.
- **On the whole.** Before the result of a stage goes onto your branch, the check runs once more on the team's version.

Only one check runs at a time, so it can use something there is only one of. It passes when the command ends with exit code 0, may take up to four hours, and has to end by itself: what it leaves running is closed, and new files that Git doesn't ignore are removed. In a folder without Git it runs only at the end. You can change it or take it away at any time in the settings of the team.

### What you see

- **The map.** The orchestrator is in the middle, with what each agent does at this moment around it. A light runs along a line when work or a message passes.
- **The path.** Every task, what it waits for, and the way to **Final**. A colour shows who works on it. **List** shows the same as rows.
- **The stages.** Above the tasks, if the goal has any. Click one to see what it is about and when it is done.
- **At the top.** The goal, how many tasks are done, what it cost and how long it has worked.

Click a member to read its chat and write to it, or choose **About** to change its name, model or what it is for. Click a task to change it, to say who should do it, or to read its result. The three signs at the top right open the messages between members, new agents, and the goal, the rules, the check and the limit of the team.

### While it runs

- **More agents:** they take tasks that are ready. If there aren't enough, the orchestrator cuts the work anew.
- **One agent less:** it stops at a safe point. Its work so far stays, and the orchestrator gives the rest to somebody else.
- **A new goal or a new task:** the orchestrator hears of it and changes the plan.
- **Pause** lets each of them finish its step. After an update, a crash or a restart, **Go on** continues where the team stopped.
- **Stop when it cost** pauses the team at an amount you set.
- **A team from before 0.2.4** keeps the number of agents it has until you raise it in its settings.

Many agents use up a plan or a balance faster. A Ghost Pro plan allows a number of requests at once, and agents wait for their turn beyond that.

## Searching the web

Ghost searches by itself, free and without a key. It asks DuckDuckGo and, depending on the question, sources such as Stack Overflow, Microsoft Learn, MDN, npm, crates.io, GitHub, Wikipedia, OpenAlex and arXiv. Then it opens up to eight of the best pages and gives the model the passages that fit, with address and date. Click a search in the conversation to see which pages it used.

- The words of a search go to these services, so Ghost is told to leave private details out. Once it has seen something secret in a session, it asks before it searches.
- Ghost says who it is and doesn't get around tests for humans. When DuckDuckGo wants one, Ghost leaves it alone for a few minutes and uses the smaller sources. Results can be thinner then.
- Some sites don't let programs read their pages. Of those the model sees only the summary.
- With an OpenCode key you can switch on **Paid search as a reserve** under Settings. It is asked only when DuckDuckGo gives nothing, at $0.01 each, and also has to be switched on in the OpenCode Console.

## Guides

`skills` holds the guide library, sorted into categories. The model sees only the names. It searches when a task calls for one and loads that one guide, so all 145 guides cost almost nothing. Type `/` and a name to use one yourself. Your own go in `.ghost\skills` in your user folder.

Ghost also reads `AGENTS.md` and `.agents\skills` in the open project, and `.agents\AGENTS.md` in your user folder. [The instruction files](INSTRUCTIONS.md) explains those.

## Keys

| Keys | Action |
|---|---|
| Enter, Shift+Enter | Send, new line. While it works, it finishes its thought and then reads your message |
| Esc twice | Stop |
| Ctrl+Alt+Esc | Stop every agent, from any app |
| Ctrl+K | Go to a session or do something |
| Ctrl+N, Ctrl+B, Ctrl+J | New session, session list, side pane |
| Ctrl and +, −, 0 | Larger, smaller, normal text |
| `@`, `/` | Mention a file, use a guide or command. `/init` writes an AGENTS.md for the project, `/review` checks your uncommitted changes |

## In a terminal

The installer also puts `cli\ghost.exe` in Ghost's folder. It uses the same key and settings.

```powershell
ghost "find out why the tests fail"
```

`--mode plan|ask|auto|full` sets the freedom, `--session ID` continues a session, `--copy` works in a separate copy, `--json` prints every event for scripts.

## Notifications

When the window isn't in front, a Windows notification says that work is finished, has stopped with a problem, or needs you. A click opens that session. Questions with a few short answers have them as buttons, and a permission has **Allow once** and **Refuse** if all of it fits there. Longer ones, and changes to files, open in Ghost, so you never allow something you couldn't read. When Ghost stops and stages of the road map are left, **Keep going** sends it on without opening the window. Switch notifications off in Settings, under Agent.

## New versions

Ghost asks its page on GitHub for a new version when it starts and twice a day. Nothing about you is sent. When there is one, a button at the top right says so and shows what's new. **Update now** downloads the installer, compares it with the checksum on GitHub, closes Ghost, and opens the new version. While work is running, choose **Update, then carry on**: Ghost brings every session to a safe point, updates, and goes on where it stopped, also while you sleep. Background commands and open programs end, and Ghost starts again what it needs. You can call it off until Ghost closes. If the update fails, the version you had stays.

Switch this off or look by hand in Settings, under Updates. A copy you built yourself only links to the page.

**Removing Ghost** works from the Windows settings, like any app. Your sessions and settings stay unless you tick the box.

## A second copy

If the drive with your projects breaks, everything on it is gone. In Settings, under **Second copy**, choose a folder on another drive. Ghost then keeps there:

- each project you used lately, as normal files and with its whole Git history
- your chats and Ghost's notes

It copies what is new after each commit and at the end of each turn, at most once a minute. Files that Git ignores, such as build output and `.env`, are left out, and so are the keys saved in Ghost. If a copy fails, for example because the drive isn't connected, a line above Settings says so. A note in the folder explains how to get things back. Ghost only ever reads the originals, and another Ghost that uses the same folder gets a copy of its own there. When you delete a chat, its copy goes too.

## Disk space

Builds leave gigabytes behind. In Settings, **Storage** shows how full the drive is, what in your projects can be made again and is safe to clear, and how much Ghost itself keeps. Large files that aren't build output, such as the disk of a virtual machine, are only shown.

- **Tidy up after Rust builds** is on. In projects Ghost works in, it clears the compiler's notes that weren't used for three days. The next build of those parts takes longer, nothing else changes.
- Ghost hears of it when much lies around or the drive is nearly full.

## Looks

**Blood** is the look Ghost starts with: black and red, after the [Blood language](https://blood-lang.org). **Graphite**, **Paper** and the see-through **Glass** are in Settings, under General, or type *theme* after Ctrl+K. Ghost's cursor wears the colour of the theme.

## Two windows

Ghost opens with its new window, which is written in Blood. It starts faster and needs less memory. Sessions, settings and keys are the same in both, and running work isn't tied to a look.

To change, go to Settings, General, **Window**. Ghost closes and comes back in the other one, so this waits until its work is done. [Teams](#teams) are only in the new window.

- Hold Shift while Ghost starts and the earlier window opens, this one time. Ghost also takes it by itself if the new one can't open.
- Files go in with the plus, `@`, Ctrl+V or by dropping them on the window. Ctrl+Shift+V pastes a picture when there is text in the clipboard too.

## Where things are kept

Sessions, settings, memory, undo snapshots and separate copies are in `.ghost` in your user folder. The key is in Windows Credential Manager. Requests go to the provider you chose, plus the sites and servers the agent uses for a task.
