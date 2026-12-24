# Skill index

145 skills in 14 categories. Each line is the skill's name and the description from its `SKILL.md`.

## code-craft

- `refactor-untested-code`: Restructure code that has no tests without changing what it does, using recorded output and small steps. Use to clean up or refactor legacy code. To move code into more files, use split-large-files.
- `split-large-files`: Break a file of a thousand lines or more into modules without breaking imports, load order or git history. Use when a file or class is too big and should be split up.
- `library-api-design`: Design the public functions and types of a library, SDK or shared module so they can grow without breaking callers. Use for a package's API. For REST endpoints use http-api-design.
- `http-api-design`: Design REST or JSON endpoints - status codes, errors, pagination, partial updates, versioning. Use when adding or reviewing web API routes, whatever the framework.
- `error-handling-design`: Decide which errors to raise, return, wrap, log or show, and what each message says. Use when errors are swallowed, vague, logged twice or shown raw to users.
- `concurrency-and-cancellation`: Write concurrent or async code with limits, timeouts, cancellation and clean shutdown. Use for parallel jobs, worker pools, queues or stoppable tasks. For an existing hang use deadlocks-and-races.
- `retries-and-idempotency`: Make calls to unreliable services safe to repeat - backoff, idempotency keys, webhooks, outbox. Use when adding retries, handling webhooks or stopping double charges and duplicate jobs.
- `caching-and-invalidation`: Add a cache that doesn't serve wrong data - keys, expiry, invalidation, stampedes, HTTP cache headers. Use when adding caching or when users see stale data.
- `messy-input-parsing`: Parse logs, config, loose JSON, LLM output or odd text formats with useful errors and recovery. Use when writing a parser or a growing regex. For spreadsheet files use clean-csv-and-excel.
- `dates-and-time-zones`: Store, compute, compare and display dates, times, durations and recurring events correctly. Use for schedules, reminders, deadlines, daylight saving bugs or dates that are one day off.
- `unicode-text`: Handle encodings, emoji, accents, case, sorting and text length correctly. Use for garbled characters, broken truncation, name matching, search or user names in any language.

## languages-and-frameworks

- `rust-code`: Write current Rust - ownership choices, error types, async with Tokio, traits, Cargo setup. Use when writing or fixing Rust, including borrow checker errors and non-Send futures.
- `typescript-types`: Type TypeScript strictly without any or casts, and set up tsconfig for current versions. Use for type errors, generics, tsconfig, module resolution or validating outside data.
- `python-projects`: Set up and write current Python - pyproject, uv, ruff, typing, asyncio, packaging. Use for Python scripts, packages or tools. For web APIs use fastapi-services.
- `csharp-and-dotnet`: Write current C# on modern .NET - nullable types, async, dependency injection, records, spans, project files. Use for C# code, ASP.NET services or moving off .NET Framework.
- `go-code`: Write current Go - errors, contexts, goroutines, interfaces, slog, net/http routing, modules. Use when writing or reviewing Go services and tools.
- `modern-cpp`: Write safe current C++ with CMake - ownership, views, error returns, warnings, sanitizers, MSVC and Clang differences. Use for C++ code, builds or memory bugs.
- `react-components`: Write React 19 components - state, effects, refs, forms, Suspense, the compiler. Use for React components or hooks, extra renders or effect loops. For App Router files use nextjs-app-router.
- `svelte-5-components`: Write Svelte 5 with runes, snippets and SvelteKit, and convert Svelte 4 code. Use for any .svelte file, $state or $effect problems, stores or load functions.
- `nextjs-app-router`: Build Next.js App Router apps - server and client components, caching, server actions, proxy, async params. Use for Next.js routes, stale pages, hydration or upgrade errors.
- `node-services`: Build Node.js HTTP services and scripts - ES modules, streams, async errors, shutdown, built-in features. Use for Express, Fastify or plain Node back ends.
- `fastapi-services`: Build Python web APIs with FastAPI, Pydantic 2 and SQLAlchemy 2 - dependencies, sessions, async rules, validation. Use for FastAPI code or old Pydantic 1 style.
- `tauri-apps`: Build Tauri 2 desktop apps - commands, permissions, events, state, bundling, updater. Use for Tauri code, "not allowed" errors or moving from Tauri 1.
- `powershell-scripts`: Write PowerShell that works in 5.1 and 7 - quoting, native commands, errors, encoding, pipelines, parameters. Use for .ps1 scripts, modules or Windows admin tasks.
- `tailwind-css`: Style with Tailwind CSS 4 - CSS-first theme, renamed utilities, variants, dynamic classes, upgrading from 3. Use when a project has Tailwind or its classes have no effect.

## testing

- `test-cases-for-a-change`: Choose which cases to test, at which level, for a new feature or bug fix, and prove the tests can fail. Use when asked to write tests for something just built or fixed.
- `tests-for-existing-code`: Add a first useful test suite to a project or module that has none. Use when asked to add tests or coverage to old code. To restructure the code itself, use refactor-untested-code.
- `flaky-tests`: Find why a test passes and fails at random, measure the rate, fix the cause and prove it. Use for intermittent CI failures, or tests that pass alone and fail together.
- `browser-tests`: Write Playwright end-to-end tests that stay stable - locators, sign-in state, network control, traces. Use for tests that drive a real web page or replacing Cypress or Selenium.
- `snapshot-and-visual-tests`: Test output against stored text or screenshots without noisy diffs. Use for snapshot files, golden files, visual regression, or snapshots everyone updates blindly.
- `property-tests-and-fuzzing`: Generate inputs to find bugs that hand-picked cases miss, using Hypothesis, fast-check, proptest or a fuzzer. Use for parsers, encoders, math, sorting and state machines.
- `mocks-and-fakes`: Decide what to replace in a test and how - HTTP, clock, files, services. Use when tests need mocks, break on every refactor, or pass while the real thing fails.
- `database-tests-and-fixtures`: Test code that uses a database against a real one, with fast isolation and readable test data. Use for repository or query tests, factories, seeds and fixtures.

## diagnosis-and-speed

- `cpu-profiling`: Profile a slow program or function and speed up the part that matters. Use when code, a script or a server burns CPU or takes too long. For SQL use postgres-slow-queries, for pages slow-page-loads.
- `memory-leaks`: Find why memory keeps growing in Node, browsers, Python, .NET, Rust or C++, and prove the fix. Use for out-of-memory errors and processes that grow until restarted.
- `deadlocks-and-races`: Find why a program hangs, freezes or gives different results by timing, using stack dumps and race detectors. Use for hangs, deadlocks, data races and frozen windows.
- `windows-crash-dumps`: Capture and read Windows crash dumps for native and .NET programs with WinDbg or cdb. Use for access violations, 0xC0000005, silent exits and crashes on a customer's PC.
- `slow-builds`: Measure and shorten build times for Cargo, TypeScript, Vite, MSVC, .NET and Gradle. Use when compiling, bundling or rebuilding after a small edit takes too long.
- `slow-page-loads`: Improve how fast a web page loads - LCP, layout shift, images, fonts, scripts, server time. Use for a slow site or poor Lighthouse score. For lag after loading use janky-interfaces.
- `janky-interfaces`: Fix lag in a page or app that has already loaded - slow typing, stuttering scroll or animation, poor INP. Use when clicks, scrolling or dragging feel slow.
- `find-breaking-commit`: Find which commit, dependency or setting broke something, with git bisect and comparison of environments. Use when it worked before, or works on one machine and not another.
- `failed-network-requests`: Diagnose requests that fail or time out - DNS, proxy, TLS certificates, CORS, ports, firewalls. Use for connection refused, certificate, CORS or "works in curl" problems.

## data-and-databases

- `database-schema-design`: Design tables, keys, types, constraints and indexes for a new SQL database or feature. Use when modelling data. To change tables that hold live data use live-database-migrations.
- `live-database-migrations`: Change tables that are in use without downtime or data loss - locks, backfills, expand and contract. Use for any migration on a production database, mainly Postgres and MySQL.
- `postgres-slow-queries`: Find and fix slow PostgreSQL queries by reading EXPLAIN plans, choosing indexes and rewriting. Use when a query, page or job on Postgres is slow.
- `database-transactions`: Prevent lost updates, double bookings, negative stock and deadlocks with transactions, locks and constraints. Use when two users or workers can change the same rows.
- `sqlite-in-apps`: Use SQLite inside a desktop, mobile or server app - pragmas, locking, migrations, backup, types. Use for "database is locked", choosing settings or storing app data.
- `clean-csv-and-excel`: Load and clean CSV or Excel files from people - encodings, lost zeros, mixed dates, duplicates, totals. Use for importing or tidying messy files. For analysis code use pandas-dataframes.
- `pandas-dataframes`: Write correct, fast pandas 3 code - copy-on-write, string dtype, joins, groupby, large data. Use for DataFrame analysis, pandas warnings or code written for pandas 1 or 2.
- `rerunnable-data-pipelines`: Build imports, syncs and scheduled data jobs that can stop, rerun and backfill without duplicates or gaps. Use for ETL, scrapers, API syncs and nightly jobs.

## security

- `login-and-sessions`: Build sign-in safely - password hashing, sessions, tokens, OAuth, passkeys, resets, rate limits. Use for login, sign-up, "remember me" or password reset. For who may do what use permission-checks.
- `permission-checks`: Enforce who may see or change what - ownership, roles, tenants, admin actions. Use when adding multi-user features, or when changing an id in a URL shows someone else's data.
- `secrets-handling`: Keep API keys and passwords out of code, logs, builds and git, and respond to a leaked one. Use for .env files, credentials, key storage in apps or a committed key.
- `dependency-risk`: Judge whether a package is safe to add and sort real risks from audit noise. Use before installing something, for npm audit or CVE reports, or a compromised package.
- `file-upload-safety`: Accept files from users safely - type checks, size, names, storage, images, archives, serving them back. Use when adding or reviewing uploads, avatars, attachments or zip import.
- `injection-and-untrusted-input`: Stop outside input from becoming SQL, shell, HTML, paths, URLs or objects - injection, XSS, traversal, SSRF. Use when code passes user or web data to any of these.
- `app-threat-review`: Review a whole app or design for how it could be abused and rank what to fix. Use for a security review, a threat model or "is this safe to launch?". Defensive only.

## delivery

- `github-actions-ci`: Write and fix GitHub Actions workflows - triggers, caching, matrices, permissions, secrets, pinned actions. Use for CI setup, slow or failing workflows and publishing from CI.
- `docker-images`: Write small, cacheable, secure Dockerfiles and Compose files for Node, Python, Go, Rust or .NET. Use when containerising an app or when an image is large, slow or won't stop.
- `releases-and-versioning`: Choose version numbers, write changelogs, tag and publish to npm, PyPI, crates.io or GitHub Releases. Use when cutting a release or publishing a package.
- `dependency-upgrades`: Upgrade packages or a framework across major versions in safe steps. Use for outdated dependencies, breaking changes, peer conflicts or lockfile trouble.
- `logs-and-metrics`: Add logs, metrics and traces that answer real questions - fields, levels, names, alerts, OpenTelemetry. Use when a service is hard to debug in production or logs are noise.
- `app-configuration`: Design settings for a service or app - sources, precedence, validation, defaults, user files. Use for env vars, config files, feature settings or a setting that is missing in production.
- `deploys-and-rollbacks`: Ship changes so they can be undone - health checks, gradual rollout, feature flags, rollback plans. Use before a risky deploy or when a release has broken production.
- `monorepo-setup`: Put several packages or apps in one repository with workspaces, shared config, task caching and clear boundaries. Use for pnpm, Turborepo, Cargo or uv workspaces.

## windows-and-desktop

- `win32-windows-and-dpi`: Build or fix native Win32 windows - DPI scaling, custom title bars, dark mode, painting, message loops. Use for C++, Rust or C# code that calls the Windows API for UI.
- `windows-installers`: Build a Windows installer and sign it - Inno Setup, WiX MSI, MSIX, SmartScreen, upgrades, uninstall. Use for setup.exe, MSI, code signing or "unknown publisher" warnings.
- `system-tray-apps`: Build an app that lives in the Windows notification area - menu, single instance, autostart, notifications, hotkeys. Use for tray icons and small background utilities with a UI.
- `windows-background-tasks`: Run programs without a user - Windows services, Task Scheduler, accounts, recovery, logs. Use for a script that must run at boot, on a schedule or keep running.
- `windows-files-and-paths`: Handle Windows paths, locked files, long paths, safe saving, file watching and app folders. Use for "file in use", access denied, corrupt saves or where to store data.
- `office-automation`: Drive installed Excel, Word or Outlook from Python, PowerShell or C#, and close them cleanly. Use for macros, PDF export or mail merge. To build a new workbook use formula-spreadsheets.
- `python-to-exe`: Turn a Python program into a Windows executable with PyInstaller or Nuitka - data files, hidden imports, size, antivirus alarms. Use when a script must run without Python.
- `electron-apps`: Build secure Electron apps - preload bridge, IPC, sandbox, windows, packaging, updates. Use for Electron code, a blank packaged window or old nodeIntegration style.

## web-interface

- `css-layout`: Build page and component layouts that survive long text, missing content and any width, with grid, flex and container queries. Use for overflow, uneven cards, sticky or responsive problems.
- `web-forms`: Build forms people can finish - labels, validation timing, errors, autofill, saving, double submits. Use for sign-up, checkout, settings or any page with inputs.
- `large-data-tables`: Build tables with many rows or columns - sorting, filtering, sticky headers, selection, virtual scrolling, small screens. Use for admin lists, logs and data grids.
- `web-accessibility`: Make a page or component usable by keyboard and screen reader, and test it. Use for accessibility audits, WCAG, ARIA, focus problems or custom widgets.
- `web-motion`: Add or fix animation - transitions, entering and leaving, layout changes, page transitions. Use when something should move. For lag use janky-interfaces, for stories told by scrolling scroll-stories.
- `dark-themes`: Add a dark theme to an existing site or app - colours, images, theme switch, no white flash. Use for dark mode. To name and structure colours and sizes use design-tokens.
- `design-tokens`: Turn scattered colours, sizes and fonts into named tokens and move components onto them. Use for a design system, theming, white-label brands or hundreds of hard-coded colours.
- `web-charts`: Choose and build charts for the web that read correctly - scales, labels, colour, tooltips, live data. Use for graphs in dashboards or reports, with SVG, canvas or a library.
- `landing-pages`: Write and lay out a page that sells or explains one product - message, order, proof, call to action. Use for home, product, launch or waitlist pages.
- `empty-loading-error-states`: Design what a screen shows with no data, while loading, offline, on failure or without access. Use for spinners, skeletons, empty lists, error pages and toasts.
- `dialogs-menus-and-popovers`: Build modals, dropdowns, tooltips and comboboxes with native dialog, popover and anchor positioning. Use for overlays, z-index fights, focus trapping or clipped menus.
- `css-visual-effects`: Add visual effects to web pages - grain, glass, soft gradients, duotone photos, masks, shaped images, glows. Use when a page needs texture, depth or an unusual shape.
- `drag-and-drop`: Design and build dragging for sortable lists, boards, file drops and resizable panels that works with mouse, touch and keyboard. Use when items should be reordered or moved by hand.
- `html-emails`: Design and code HTML emails that hold up in different mail programs, in light and dark mode. Use for newsletters, receipts, account mails, templates or a layout that breaks in one mail program.
- `image-galleries`: Design photo grids, portfolios, carousels and full-screen viewers. Use for a gallery, masonry, lightbox, slider or a page that shows creative work.
- `online-shop-pages`: Design product lists, product pages, cart and checkout for an online shop. Use for shop themes, product cards, variant choices, filters, or a shop where people leave before paying.
- `reading-pages`: Design pages made for long reading - articles, blogs, documentation, essays - with comfortable text, headings, quotes and figures. Use when a text page looks dull or is tiring to read.
- `site-navigation`: Design headers, menus, mobile navigation, breadcrumbs and footers so visitors find pages. Use for a navbar, burger menu, mega menu, sticky header or a site whose pages are hard to find.
- `website-redesign`: Give an existing website a new look without losing content, search ranking or working features. Use when asked to modernise, restyle, refresh or rebuild a site that is already in use.

## graphic-design

- `logo-design`: Design a logo or wordmark from brief to final SVG files, with construction, small sizes and variants. Use for a new logo, brand mark or redraw.
- `svg-icon-sets`: Draw a set of matching interface icons in SVG and export them for web and apps. Use for UI icons, favicons, app icons and .ico files. For a company mark use logo-design.
- `svg-by-hand`: Write SVG code for illustrations, shapes and paths - curves, arcs, masks, gradients, text, optimising. Use when drawing in SVG or when a path, clip or viewBox looks wrong.
- `font-pairing`: Choose typefaces and set a type scale, with licences, loading and language support checked. Use for picking fonts, headings that look off or type for a brand.
- `color-palettes`: Build a colour palette from a brief or brand colour - ramps, roles, contrast, colour blindness, OKLCH. Use for choosing colours, tints and shades, or colours that clash.
- `poster-layout`: Compose a poster, flyer, cover or event graphic around one strong idea. Use when designing one. For feeds and link previews use social-media-images, for bleed and CMYK print-ready-files.
- `social-media-images`: Make images for posts, stories, link previews, thumbnails and banners at the right size and crop. Use for Open Graph images, YouTube thumbnails or a set in several formats.
- `print-ready-files`: Prepare PDFs for a print shop - bleed, trim, CMYK, black text, resolution, fonts, checks. Use for business cards, brochures, stickers or a file the printer rejected.
- `images-from-code`: Generate textures, backgrounds, wallpapers and data art with Python, canvas or SVG. Use for noise, gradients without banding or many image variants. For fabric repeats use pattern-design.
- `photo-treatment`: Crop, colour, sharpen, cut out, resize and batch-edit photos with Pillow or ImageMagick. Use for mixed photos that must match, duotones, product shots or web export.
- `explanatory-diagrams`: Draw architecture, flow, sequence and process diagrams that a reader understands, in Mermaid or SVG. Use to explain a system, process or decision in a picture.
- `brand-guidelines`: Create a visual identity system and a guide others can follow - logo use, colours, type, images, tone, templates. Use for a brand book, style guide or materials that all look different.
- `image-to-vector`: Turn a pixel image, scan or sketch into clean vector shapes by tracing or redrawing. Use for a logo that only exists as JPG, hand drawings, cutting files, or a traced SVG full of ragged points.
- `infographics`: Turn facts, numbers or a process into one clear, attractive graphic that explains itself. Use for an infographic, fact sheet, visual summary or statistics that should be shared as a picture.
- `product-mockups`: Show a design on real things - screens, packaging, clothing, signs, business cards - so it looks real. Use for presentation images, shop pictures, portfolio pieces or app screenshots in devices.

## app-design

- `ai-chat-interfaces`: Design interfaces for AI assistants - chat, streaming answers, sources, tool activity, approvals, mistakes. Use for a chatbot, copilot panel, agent view or prompt box in any product.
- `creative-tool-interfaces`: Design editors where people make things - drawing, layout, video, audio, node or whiteboard tools - with canvas, tools, layers and properties. Use for any app with a canvas or timeline.
- `dashboard-design`: Design dashboards and overview screens that answer questions at a glance - choosing figures, order, comparison, filters. Use for admin panels, analytics, monitoring or a dashboard nobody reads.
- `design-from-reference`: Turn a mockup, screenshot, sketch or Figma design into a real interface, faithfully or in its spirit. Use when the user shows a picture and wants a screen like it.
- `desktop-app-design`: Design layouts for desktop programs - panels, toolbars, menus, sidebars, density, keyboard use, several windows. Use for a Windows, Mac or Linux app or a web app used all day at a desk.
- `game-interfaces`: Design game menus, HUDs, inventories, prompts and feedback for mouse, controller and touch. Use for health bars, pause menus, title screens or a game screen that is cluttered or unreadable.
- `interface-copy`: Write the words in an interface - buttons, labels, hints, errors, confirmations, notifications - clearly and in one voice. Use when text in an app is vague, stiff, too long or inconsistent.
- `mobile-app-design`: Design screens and navigation for phone and tablet apps on iOS and Android. Use for a new mobile app, a screen that feels cramped, tab bars, gestures or adapting one design to both systems.
- `onboarding-flows`: Design the first minutes in an app - sign-up, first run, permissions, empty accounts, tips. Use for a welcome flow, product tour, setup wizard or when new users leave before doing anything.
- `search-and-filters`: Design search boxes, suggestions, result pages, filters and sorting. Use for finding things in an app, shop, library or admin tool, or when searches return nothing useful.
- `settings-screens`: Organise settings, preferences, account and profile screens so options are easy to find and safe to change. Use for a settings page that has grown messy or a new preferences window.
- `usability-review`: Review an interface for usability and visual problems and rank what to fix. Use when asked for design feedback, a critique, a UX audit or why people struggle with an app or website.

## digital-art

- `ai-image-prompts`: Write prompts for image generators, keep a series consistent, and correct and use the results. Use for making pictures with AI, results that look generic, or wrong text, hands and details.
- `character-design`: Design characters and mascots with a clear personality - shape, proportion, face, pose, costume, turnaround sheets. Use for a mascot, game hero, avatar set or story figure.
- `collage-and-compositing`: Combine photos, cut-outs, textures and drawing into one picture, as an obvious collage or a believable scene. Use for photo montages, mixed-media art or cut-outs that look pasted in.
- `custom-lettering`: Draw or adapt letters for a word, title, wordmark or headline - construction, spacing, joins, effects. Use when a font alone is too ordinary, or drawn letters look uneven.
- `digital-illustration`: Plan and make an illustration for a story, article, website or product, from idea and sketch to finished picture. Use for spot art, editorial or hero illustrations, or a series in one style.
- `emotes-and-stickers`: Design emotes, emoji, badges and sticker packs for Twitch, Discord, Telegram and chats that read at tiny sizes. Use for chat graphics, reaction faces or animated stickers.
- `environment-art`: Design places and backgrounds - landscapes, rooms, cities, game levels - with depth, mood and story. Use for concept art, scene backgrounds, scenic wallpapers or scenes that look flat.
- `game-tiles-and-maps`: Design tilesets and tile maps - ground, edges, corners, variations, decoration - that join without seams and don't look repetitive. Use for 2D game worlds, level art or visible lines between tiles.
- `light-and-shadow`: Light and shade artwork so forms look solid and the mood is right - values, light direction, shadows, coloured light. Use for flat or muddy drawings, renders, icons with depth or painted scenes.
- `pattern-design`: Design seamless repeating patterns for fabric, wallpaper, packaging, backgrounds and brands. Use for a repeat, a textile print, or a pattern where seams, rows or gaps show.
- `pixel-art`: Draw pixel art - sprites, icons, portraits, small scenes - with a fixed grid, limited palette, clean lines and shading. Use for retro game graphics or pixel work that looks blurry, noisy or stiff.
- `sprite-animation`: Animate game characters and effects frame by frame - walk, run, jump, attack, idle, explosions - with timing and clean sheets. Use for sprite sheets or animation that looks stiff, floaty or jittery.

## motion-and-3d

- `3d-scenes-and-renders`: Model, light and render 3D scenes in Blender or similar, by hand or by script. Use for product renders, 3D illustrations, simple models, or renders that look plastic, noisy or lifeless.
- `canvas-art`: Make living, interactive visuals in the browser - particles, flow fields, generative animation, pointer effects. Use for animated backgrounds, creative coding or an experience that reacts to the user.
- `looping-animations`: Make short animations that repeat without a visible jump, as GIF, video, or web animation. Use for animated backgrounds, loaders, cinemagraphs, social loops or a GIF that is too large or grainy.
- `motion-graphics`: Plan and design moving graphics for video - titles, explainers, intros, lower thirds, animated type and data. Use for a promo clip, logo intro, product video or text animation.
- `scroll-stories`: Design pages that tell a story while scrolling - fixed scenes, step-by-step graphics, chapters, reveals. Use for scrollytelling, product stories, long reads with visuals or annual reports.
- `shader-art`: Create moving colour fields, distortions, noise, patterns and picture effects with shaders. Use for GLSL or WGSL, animated gradients, image transitions, or a shader that is black, banded or slow.
- `svg-animation`: Animate SVG drawings - icons, logos, illustrations, diagrams - with line drawing, morphing, moving parts and characters. Use for animated logos, icon feedback or living illustrations on a page.
- `textures-and-materials`: Create seamless surface textures and materials - wood, stone, fabric, metal, stylised - with colour, roughness and relief. Use for 3D models, games, mockups or backgrounds with a material feel.
- `web-3d-scenes`: Design and build 3D scenes on web pages with three.js or similar - models, camera, light, interaction. Use for product viewers, 3D heroes, configurators or a scene that looks flat or runs slowly.

## writing-and-documents

- `technical-docs`: Write guides, tutorials, reference pages, runbooks and decision records that work when followed. Use for product or developer documentation. For a repository's front page use readme-files.
- `readme-files`: Write or fix a README so a stranger can tell what the project is and run it. Use for a repository's front page. For longer guides use technical-docs.
- `formula-spreadsheets`: Build Excel workbooks with live formulas, inputs, checks and formatting using openpyxl or XlsxWriter. Use for budgets, trackers, models and reports as .xlsx.
- `slide-decks`: Plan and build presentations as editable PowerPoint files with python-pptx, one point per slide. Use for decks, pitches, talks and .pptx templates.
- `long-source-summaries`: Summarise long reports, transcripts, threads or several documents faithfully, with traceable claims. Use for meeting notes, digests, "what does this say?" and comparing papers.
