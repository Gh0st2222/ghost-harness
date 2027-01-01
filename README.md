<img alt="Ghost. A desktop agent for code, design and everyday work, with a cursor of its own." src="docs/pictures/banner.png">

<p align="center">
  <a href="https://github.com/Gh0st2222/ghost-harness/releases/latest"><b>Download for Windows</b></a> &nbsp;·&nbsp;
  <a href="docs/PRO.md">Ghost Pro</a> &nbsp;·&nbsp;
  <a href="docs/GUIDE.md">Guide</a> &nbsp;·&nbsp;
  <a href="skills/INDEX.md">145 skills</a> &nbsp;·&nbsp;
  <a href="docs/BUILDING.md">Build it</a>
</p>

Ghost is a Windows app that works on your computer with you. Say what you want, and it reads your files, writes code, runs commands, opens pages in its own browser and uses the desktop apps you allow. It is written in Rust and built around DeepSeek V4.1 Flash on OpenCode Go, and works with many other services too. You bring your own key.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/pictures/hero-light.png">
  <img alt="Ghost has built a tide clock and is trying it out in its own browser. The task list shows three of four steps done." src="docs/pictures/hero-dark.png">
</picture>

## It has its own cursor, and its own screen

Ask for something in an app, and Ghost asks which window it may use. It sees and controls only that one, in the background, even when other windows cover it. Your mouse and keyboard stay yours, so you can keep working.

Programs it starts itself, for example to test what it built, open on a second Windows desktop that you don't see. They can't cover your windows or catch your mouse, and you can watch them in the side pane.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/pictures/window-light.png">
  <img alt="On its own screen, Ghost has typed a boat, a berth and a time into a program called Harbour log and pressed Add arrival. Buttons above it say: I want to use it, and Close it." src="docs/pictures/window-dark.png">
</picture>

## You see every change

Each edit appears as a diff, wrapped so you never scroll sideways, and a click shows the lines around it. Point at a line, leave a comment and send it back, like in a code review. Undo one file or a whole turn, or commit and push from the same place. Ghost checks a file right after editing it and fixes the errors it caused.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/pictures/changes-light.png">
  <img alt="The Changes tab with two edited files. A comment under one line asks: Name this number. What is 0.84?" src="docs/pictures/changes-dark.png">
</picture>

## It keeps going until it's done

A goal too large for one task list gets a road map, with every stage and the time it took. Ghost can give a stage a finish line, and choose a number that shows how far the goal really is. If that number stands still for hours, Ghost hears of it and decides what to do. Click **I'm sleeping**, and it works by itself until everything is done, within the spending limit you set. A new version of Ghost doesn't end the work either: it stops at a safe point, updates, and carries on.

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/pictures/road-light.png">
  <img alt="Ghost turns the tide clock into a display for the harbour office. The road map shows two of four stages done, with their times, and the finish line and tasks of the third. A small line shows 23 of 30 checks passing. Below it says: Ghost keeps working until all is done." src="docs/pictures/road-dark.png">
</picture>

## It asks when it matters

You choose how much it may do alone, and switch at any time with Shift+Tab.

| Mode | What it does |
|---|---|
| **Plan** | Looks and thinks, changes nothing |
| **Ask** | Asks before each edit and command |
| **Auto** | Works freely in the project, asks before risky steps such as publishing, deleting or installing |
| **Full access** | Doesn't ask, except before something that could wipe a drive |

<picture>
  <source media="(prefers-color-scheme: light)" srcset="docs/pictures/question-light.png">
  <img alt="Asked for a concert poster, Ghost offers three directions to choose from." src="docs/pictures/question-dark.png">
</picture>

## And also

- **Your choice of model.** OpenCode, Anthropic, OpenAI, Google, OpenRouter and many more, models on your own computer with Ollama or LM Studio, any server with a compatible address, or **Ghost Pro** with the AI included. Change it in the middle of a session.
- **Commits and pushes by itself.** Switch on Auto-push once for a project, and finished work goes to GitHub without you asking. It never overwrites anything there, and commits that seem to hold a key stay on your computer.
- **GitHub.** Open a pull request, let Ghost fix its failed checks, or hand it an issue.
- **Talk to it while it works.** Just send a message. It finishes its thought, reads you before its next step, and goes on from there.
- **Background commands.** Servers and long builds keep running, and Ghost picks the work up again when one ends.
- **It learns how you work.** Ghost keeps short notes for itself, for example after you correct it, and changes or drops them when they no longer hold. You see each one and can take it back.
- **Long work without losing the thread.** When a conversation gets too long, Ghost keeps what you said word for word, its notes, and the parts of files it is working on.
- **A second copy.** Choose a folder on another drive, and Ghost keeps your projects with their history, your chats and its notes there too.
- **A report when you wake up.** After a night of work it says what is done, what it decided for you, and what is left.
- **Its own web search,** free and without another key. It asks several sources, reads the best pages and quotes the parts that matter, with address and date.
- **Tells you when it's done.** A Windows notification comes when work is finished or something needs you. Short questions can be answered right there, and **Keep going** sends it on when part of the road map is left.
- **Review without losing your place.** Changed words stand out inside a line, and you tick off the files you've looked at.
- **See where the time went.** One click shows how many hours went into waiting, thinking and commands, and what took longest. Ghost sees it too.
- **Several sessions at once,** each in its own copy of the project if you like.
- **Pictures and documents.** Paste a screenshot, or give it PDF, Word, Excel and PowerPoint files. The Gallery shows the last 30 pictures Ghost looked at.
- **145 skills** for code, testing, data, security, design and writing. It loads only the one a task needs.
- **MCP servers, a terminal version, and three themes.**

[The guide](docs/GUIDE.md) covers all of it, with the shortcuts.

## Ghost Pro: the AI included

Ghost stays free with your own key. **Ghost Pro** is the same app on one bill: no keys to juggle, DeepSeek V4.1 Flash 1214 on every plan, and usage limits you can see at a glance.

| | **Starter** $20/mo | **Pro** $50/mo · *Most popular* | **Max** $100/mo | **Max X2** $200/mo |
|---|---|---|---|---|
| For | Evenings and side projects | Every day | Heavy days, across several projects | Overnight runs and the heaviest days |
| AI included / month · approx. | **≈ $110+ worth** | **≈ $290+ worth** | **≈ $590+ worth** | **≈ $1,190+ worth** |
| In any 5 hours | 10% of the month | 10% of the month | 10% of the month | 10% of the month |
| In any week | 50% of the month | 50% of the month | 50% of the month | 50% of the month |
| Model | DeepSeek V4.1 Flash 1214 | Same | Same | Same |
| Requests at once | 1 | 2 | 4 | 8 |
| Computers | 1 | 2 | 3 | 5 |
| Commercial-use licence | ✓ | ✓ | ✓ | ✓ |

- **Plans right in the app.** **Subscribe or sign in** under Settings opens the four plans as cards — the price, what each plan includes, and what it adds to the plan before it (Pro: *2.6× the AI usage of Starter*). Pick one and Ghost shows a code and takes you to checkout. Once you are on a plan, **Upgrade** opens the same screen: pick the plan you want and the billing portal opens in your browser — a higher plan applies at once, and a lower plan takes effect at the end of the period you already paid for. Your current plan is marked. **Continue with Google** or **Continue with GitHub** at the top of the plans dialog links the plan to your account instead of one computer: buy once, and every computer where you sign in to that account joins the plan by itself.
- **Every plan gets DeepSeek V4.1 Flash 1214**, the same model on every plan. Plans differ only in how much AI you get and how much can run at once.
- **Visible limits, simple percentages.** In any 5 hours up to 10% of your month's AI (20% of a week's share), in any week up to 50%, and each month the full allowance — checked on the gateway before every call, so nothing can overshoot. In the app the plan card shows three bars (5 hours, week, month) with the percentage used, and each turn on Pro says `Included in Ghost Pro`. Dollars appear only for services you pay for yourself (your own API keys and local models).
- **One bill.** Cancel any time; the plan runs to the end of the period. Payments are non-refundable, like other AI providers, and unused AI does not roll over. Every plan includes a commercial-use licence for one person on the plan's computers.
- **Or stay free:** OpenCode, Anthropic, OpenAI, Google, Ollama, LM Studio and any compatible server keep working, with or without Pro.

[Plans, limits, privacy and how connecting works](docs/PRO.md) · [Pricing page and checkout](https://pro.gh0sting.dev/) (the Pro gateway address; your Ghost shows it too).

## Install

1. Download `Ghost_0.2.0_x64-setup.exe` from the [latest release](https://github.com/Gh0st2222/ghost-harness/releases/latest) and run it. It installs for your user only. The installer isn't signed, so Windows may warn about an unknown publisher. After that, Ghost tells you about new versions and updates itself with one click.
2. Choose where your models come from and paste your key, or choose [Ghost Pro](docs/PRO.md) to have the AI included. For OpenCode you create a key in its Console, under API keys. Ghost keeps it in Windows Credential Manager.
3. If DeepSeek is refused on OpenCode, switch on the Global region in the Console, under Settings, Privacy.
4. Choose a project folder and say what you want.

Needs 64-bit Windows, tested on Windows 11. With [Git](https://git-scm.com) installed you also get undo, and with [`gh`](https://cli.github.com) the GitHub tab.

## Good to know

- **Early version.** The tests use a scripted model that plays the part of DeepSeek and of the other services. Day to day, Ghost has been used with DeepSeek on OpenCode Go. The pictures above show the real app with the scripted model, and the stage times and the score in the road map are filled in.
- **Your data** stays in `.ghost` in your user folder. What Ghost reads for a task goes to the model provider you chose, and to the sites and servers the task uses.
- **It isn't a sandbox.** Ghost asks before it reads files that usually hold secrets, but a script in your project can still get at them.
- Some apps, mostly games, ignore input from the background. Programs that run as administrator and password managers are off limits.
- **Ctrl+Alt+Esc stops every agent,** from any app, unless another program already uses these keys.

## Build it yourself

Needs Rust 1.95 or newer, Node and the Visual Studio C++ build tools.

```powershell
.\build.ps1
```

The installer lands in `target\release\installer`. [Building and testing](docs/BUILDING.md) lists the checks, and [the plan](docs/PLAN.md) explains why Ghost is built the way it is.

## Contribute

Fork it, report bugs, send pull requests. [Contributing](CONTRIBUTING.md) says how.

## Licence

**Free for personal use. Pro for work.** The [Ghost Source Licence 1.0](LICENSE.md) lets you read, change, run and share Ghost for personal, educational and evaluation use. Use at work, for a business or for clients needs any [Ghost Pro](docs/PRO.md) plan (one per person, covering the plan's computers) or a written commercial licence. Selling Ghost or offering it as a hosted service needs an [agreement](COMMERCIAL.md). The source is open to read and change, but this isn't an open source licence in the strict sense.
