<h1>
<picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/banner.png"><img src="docs/pictures/banner.webp" width="100%" alt="Ghost. A small red ghost shaped like a cursor flies past and leaves its name behind: an agent for your PC, with a cursor of its own."></picture>
</h1>

**Ghost is an AI agent that works on your Windows PC while you keep using it.** Say what you want. It reads your files, writes code, runs commands, tries things out in its own browser, and uses the apps you allow.

**Free for personal use, with your own models:** paste a key you already have, or run a model on your own computer. Written in Rust and built around DeepSeek V4.1 Flash.

[Get it](#get-it) · [What it does](#what-it-does) · [Your PC stays yours](#your-pc-stays-yours) · [Any model](#any-model) · [Free or Pro](#ghost-pro) · [Good to know](#good-to-know) · [Build it](#build-it) · [Licence](#licence)

<picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/build.png"><img src="docs/pictures/build.webp" width="100%" alt="Asked for a tide clock, Ghost reads the project, writes four files, opens the page in its own browser and clicks Tomorrow to check it."></picture>

<h2 id="get-it"><img src="docs/pictures/title-get-it.webp" width="100%" alt="Get it"></h2>

1. **[Download Ghost for Windows](https://github.com/Gh0st2222/ghost-harness/releases/latest)** and run `Ghost_0.2.4_x64-setup.exe`. It needs no administrator.
2. Bring your own model: paste a key, or pick one that runs on your computer. Without either, [Ghost Pro](#ghost-pro) has the AI included.
3. Choose a folder and say what you want.

**Windows may warn you** about an unknown publisher, because the installer isn't signed. From then on Ghost tells you about new versions and updates itself with one click.

Needs 64-bit Windows, tested on Windows 11. [Git](https://git-scm.com) gives you undo, and [`gh`](https://cli.github.com) the GitHub tab.

<sub>On OpenCode you make the key in the Console, under API keys. If it refuses DeepSeek, switch on the Global region there, under Settings, Privacy.</sub>

<h2 id="what-it-does"><img src="docs/pictures/title-what-it-does.webp" width="100%" alt="What it does"></h2>

<picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/team.png"><img src="docs/pictures/team.webp" width="100%" alt="An orchestrator stands in the middle of three agents. Lights run between them while ten tasks turn green on their way to the goal, and a click on one agent opens its chat."></picture>

**A whole team for a big goal.** An orchestrator cuts the goal into tasks, and up to 12 agents work on them at the same time, each in its own copy. Every result is checked before it counts, and with a test command of yours, Ghost itself makes sure that it passes. A goal that takes days goes in stages, and each finished one is saved in your project. The orchestrator adapts the team to the work, within your limits. Click anyone to talk to them, and add or take out agents while it runs. [How teams work](docs/GUIDE.md#teams)

| | |
|---|---|
| <picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/window.png"><img src="docs/pictures/window.webp" width="100%" alt="On a screen of its own, Ghost's red cursor types a boat, a berth and a time into a small program and presses Add arrival."></picture><br>**It has its own cursor.** In the background, in the windows you allow. Your mouse and keyboard stay yours. | <picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/changes.png"><img src="docs/pictures/changes.webp" width="100%" alt="In a list of changes, a file is opened and one line gets a comment: Name this number. What is 0.84?"></picture><br>**You see every change.** Point at a line, leave a comment, send it back. Undo a file or a whole turn. |
| <picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/night.png"><img src="docs/pictures/night.webp" width="100%" alt="The menu I am sleeping gets a goal and a limit of 3 dollars. Then the stages of a road map are finished one by one."></picture><br>**It works while you sleep.** Set a goal and a limit. In the morning a card says what is done and what it decided. | <picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/question.png"><img src="docs/pictures/question.webp" width="100%" alt="For a concert poster, Ghost offers three directions, and one is chosen."></picture><br>**It asks when it matters.** And goes on by itself when it doesn't. |

- **Talk to it while it works.** It reads your message before its next step and goes on from there.
- **Your own browser, without getting in your way.** Ghost opens a second, hidden copy of the browser you use. In Firefox and its relatives it is signed in where you are.
- **Pushes finished work.** Switch on Auto-push for a project. A second reader looks at larger changes first, and nothing on GitHub is overwritten.
- **GitHub.** Open a pull request, let Ghost fix its failed checks, or hand it an issue.
- **Keeps the thread.** Long chats are condensed, your words stay word for word, and Ghost can look up anything from before.
- **Learns how you work.** It keeps short notes, and you can read and delete each one.
- **Searches the web** for free, without another key, and says where it found things.
- **Background commands.** Servers and long builds keep running, and Ghost carries on when one ends.
- **Several sessions at once,** each in its own copy of the project if you like.
- **Keeps your disk clean.** It tidies up after Rust builds, and **Storage** shows what takes the space.
- **Pictures and documents:** screenshots, PDF, Word, Excel and PowerPoint.
- **[145 skills](skills/INDEX.md)** for code, testing, data, security, design and writing. It loads only the one a task needs.
- **And** MCP servers, a terminal version, notifications you can answer, and a second copy of your work on another drive.

[The guide](docs/GUIDE.md) covers all of it, with the shortcuts.

<picture><source media="(prefers-reduced-motion: reduce)" srcset="docs/pictures/themes.png"><img src="docs/pictures/themes.webp" width="100%" alt="The same chat in four looks: Blood, Graphite, Paper and Glass."></picture>

**Four looks.** Blood is the first, after the [Blood language](https://blood-lang.org). Graphite, Paper and Glass are in the settings.

**The window itself is written in Blood.** It opens in under a second, draws itself without a web page, and scrolls through months of work. The earlier window is still inside, one click away in the settings. [How it is built](blood/README.md)

<h2 id="your-pc-stays-yours"><img src="docs/pictures/title-your-pc-stays-yours.webp" width="100%" alt="Your PC stays yours"></h2>

You choose how much Ghost may do alone, and switch at any time with Shift+Tab.

| Mode | What it does |
|---|---|
| **Plan** | Looks and thinks, changes nothing |
| **Ask** | Asks before each edit and command |
| **Auto** | Works freely in the project, asks before risky steps such as publishing, deleting or installing |
| **Full access** | Doesn't ask, except before something that could wipe a drive |

- **Your data stays here,** in `.ghost` in your user folder. What Ghost reads for a task goes to the model you chose, and to the sites and servers the task uses.
- **Keys** are kept in Windows Credential Manager. Commits that seem to hold one aren't pushed.
- **Ctrl+Alt+Esc stops every agent,** from any app, unless another program already uses these keys.
- **It isn't a sandbox.** Ghost asks before it reads files that usually hold secrets, but a script in your project can still get at them.

<h2 id="any-model"><img src="docs/pictures/title-any-model.webp" width="100%" alt="Any model"></h2>

OpenCode, Anthropic, OpenAI, Google, OpenRouter and many more. Models on your own computer with Ollama or LM Studio. Any server with a compatible address. Change it in the middle of a session.

<h2 id="ghost-pro"><img src="docs/pictures/title-free-or-pro.webp" width="100%" alt="Free or Pro"></h2>

**Ghost is free, and you bring your own models.** Every feature of the app works without a plan. There is no trial that runs out.

- **Your own key:** OpenCode, Anthropic, OpenAI, Google, DeepSeek, OpenRouter or any compatible server. You pay that service directly, and Ghost adds nothing on top.
- **Your own computer:** models in Ollama or LM Studio need no key and cost nothing.

**Ghost Pro is for people who don't want to deal with keys.** It is the same app with the AI included, on one bill. You can still use your own models beside it.

| | **Free** $0 | **Starter** $20/mo | **Pro** $50/mo · *Most popular* | **Max** $100/mo | **Max X2** $200/mo |
|---|---|---|---|---|---|
| For | Personal projects, with your own models | Evenings and side projects | Every day | Heavy days, across several projects | Overnight runs and the heaviest days |
| Every feature of Ghost | ✓ | ✓ | ✓ | ✓ | ✓ |
| Your own keys and local models | ✓ | ✓ | ✓ | ✓ | ✓ |
| AI included / month · approx. | You bring it | **≈ $110+ worth** | **≈ $290+ worth** | **≈ $590+ worth** | **≈ $1,190+ worth** |
| Models | Any you like | DeepSeek V4.1 Flash 1214 included | Same | Same | Same |
| How much you can use | No limits from Ghost | 10% of the month in any 5 hours, 50% in any week | Same | Same | Same |
| Requests at once | No limits from Ghost | 1 | 2 | 4 | 8 |
| Computers | As many as you like | 1 | 2 | 3 | 5 |
| Licence | Personal use | Use at work too | Use at work too | Use at work too | Use at work too |

Plans open right in the app. Cancel any time, and the plan runs to the end of the period. Payments are non-refundable and unused AI doesn't roll over. [Plans, limits and privacy](docs/PRO.md) · [Prices and checkout](https://pro.gh0sting.dev/)

<h2 id="good-to-know"><img src="docs/pictures/title-good-to-know.webp" width="100%" alt="Good to know"></h2>

- **An early version.** Day to day, Ghost has been used with DeepSeek on OpenCode Go. The tests use a scripted model that plays the part of DeepSeek and of the other services.
- **The clips show the real app** with that scripted model, all in the new window. The stage times and the score in the night clip are filled in.
- **The new window is young,** and so is Blood. The earlier window stays inside the app in case the new one can't open. Teams are only in the new one.
- Some apps, mostly games, ignore input from the background. Programs that run as administrator and password managers are off limits.

<h2 id="build-it"><img src="docs/pictures/title-build-it.webp" width="100%" alt="Build it"></h2>

Needs Rust 1.95 or newer, Node and the Visual Studio C++ build tools. For the new window also [Blood](https://blood-lang.org) 0.0.29 and its LLVM; without them you get an installer with the earlier one.

```powershell
.\build.ps1
```

The installer lands in `target\release\installer`. [Building and testing](docs/BUILDING.md) lists the checks, and [the plan](docs/PLAN.md) explains why Ghost is built the way it is.

Fork it, report bugs, send pull requests. [Contributing](CONTRIBUTING.md) says how.

<h2 id="licence"><img src="docs/pictures/title-licence.webp" width="100%" alt="Licence"></h2>

**Free for personal use. Pro for work.**

- The [Ghost Source Licence 1.0](LICENSE.md) lets you read, change, run and share Ghost for personal, educational and evaluation use.
- Use at work, for a business or for clients needs any [Ghost Pro](docs/PRO.md) plan (one per person, covering the plan's computers) or a written commercial licence.
- Selling Ghost or offering it as a hosted service needs an [agreement](COMMERCIAL.md).

The source is open to read and change, but this isn't an open source licence in the strict sense.
