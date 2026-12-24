---
name: snapshot-and-visual-tests
description: Test output against stored text or screenshots without noisy diffs. Use for snapshot files, golden files, visual regression, or snapshots everyone updates blindly.
---

# Snapshot and visual tests

A snapshot says "this changed", not "this is wrong". It's worth having only if a person can look at the difference and decide within seconds.

## When to use one

| Output | Use |
|---|---|
| Generated code, SQL, config, CLI help, error messages, formatted reports | Text snapshot. This is the best case |
| Result of a compiler, parser or converter | Text snapshot per input file, in a folder of cases |
| JSON answer of an API | Snapshot of the shape after removing changing values, or a direct comparison if it's small |
| Structure of a page | Accessibility snapshot: `await expect(page.locator("main")).toMatchAriaSnapshot()` |
| Look of a component, chart, PDF | Screenshot |
| Rendered HTML of a whole component tree | Don't. Every class name change breaks it, and everybody updates without reading |
| One value or one rule | Plain assertion |

## Text snapshots

- Under about 50 lines. Longer ones aren't read. Take only the part that matters.
- Inline (`toMatchInlineSnapshot`, `insta::assert_snapshot!(x, @"")`) up to 10 lines, since the expectation stands beside the code. Files above that.
- Make the format readable: one item per line, sorted keys, no escaped newlines. For an object write your own small serialiser that prints what matters.
- Remove what changes on each run: times, ids, durations, absolute paths, versions, order of maps. Replace each with a name (`<id-1>`, `<time>`) and keep equal ones equal, so that references remain checkable.
- Normalise `\r\n` and `\` in paths, or the test fails on the other operating system. Put `*.snap text eol=lf` into `.gitattributes`.
- Name the case, not the number. `error for missing quote 1` can be judged later. `test 3 1` can't.

Commands: `vitest run -u`, `cargo insta review` (shows each one for a decision), `pytest --snapshot-update` (syrupy), `pytest --inline-snapshot=review`. On CI new snapshots must fail instead of being written. Vitest and insta do that when `CI` is set.

Never update everything to get a green run. Read each difference first and put it into one of three groups: wanted, unwanted, or caused by a changing value that should be masked. State in the report how many snapshots changed and why. If one intended change alters 80 files, the snapshots cover too much.

## Screenshots

Most noise comes from the environment, not from the code.

**Use the same machine for reference and comparison.** Fonts and smoothing differ between Windows, macOS and Linux, and between a laptop and CI. Create the references where CI runs, in the Playwright Docker image of exactly the installed version. Playwright puts the platform into the file name, so a reference made on Windows isn't found on Linux. If there's no such environment, say so, and keep the tests local instead of loosening the threshold.

**Quiet the page:**

```ts
await page.goto("/pricing");
await page.evaluate(() => document.fonts.ready);
await expect(page.getByRole("img").first()).toBeVisible();
await expect(page).toHaveScreenshot("pricing.png", {
  fullPage: true,
  mask: [page.getByTestId("live-price")],
});
```

`toHaveScreenshot` stops CSS animations, hides the text cursor and waits until two pictures are equal. You still have to handle: time (`page.clock.setFixedTime`), random and remote data (fixed fixtures), images loaded lazily (scroll first), videos, scroll bars, animations drawn by JavaScript, and web fonts from the internet (serve them locally).

**Choose what to photograph.** Components in their states, in a story or test page, at a fixed size: button (normal, hover, focus, disabled), long text, empty, error, light and dark. Plus three or four whole pages. Pictures of whole pages break with every edit to the copy.

**Threshold.** Begin with the defaults. If necessary set `maxDiffPixels` to a small number, such as 50. `maxDiffPixelRatio: 0.01` on a full page allows a missing button: 1% of 1280×4000 is 51,200 pixels.

Update with `npx playwright test --update-snapshots=changed`, then open each new picture and look at it. Vitest has the same in browser mode, with `toMatchScreenshot`.

Reference images fill the repository. Keep them small and few, or store them with Git LFS.

## Golden files for programs

A folder with `input.x` and `expected.y` per case, plus one test that runs over the folder. Adding a case then means adding two files. Show a real line-by-line difference on failure, and offer an environment variable such as `UPDATE_GOLDEN=1` that rewrites them. Compare bytes for binary formats only if the writer is deterministic. PDF, ZIP and Office files contain times, so compare the extracted content or a rendered picture.

## Check

- Run the test twice, at different times and in random order, without changes. It must stay green.
- Make a small wrong change: a colour, a margin of 4px, a word. It must fail, and the difference must show it clearly.
- Ask of every snapshot whether a colleague would notice a mistake in it. If not, replace it with two assertions.
