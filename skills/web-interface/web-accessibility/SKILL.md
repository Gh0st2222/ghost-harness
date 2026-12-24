---
name: web-accessibility
description: Make a page or component usable by keyboard and screen reader, and test it. Use for accessibility audits, WCAG, ARIA, focus problems or custom widgets.
---

# Accessible pages and components

The target is WCAG 2.2 level AA. In the EU the European Accessibility Act has applied to many consumer services since June 2025. Automatic tools find about a third to half of the problems. The rest needs the keyboard and a look with thought.

## Order of a review

**1. Keyboard, five minutes.** Put the mouse away, and press Tab through the page.

- Is the focus always visible? Does the order make sense? Can you reach everything, and get out of everything again?
- Enter and Space on buttons, arrow keys in menus, tabs and radio groups, Esc closes.
- After closing a dialog, deleting a row or changing a page: where's the focus? If it's on `body`, the user is lost.
- Sticky bars mustn't cover the focused element (`scroll-padding`).

**2. Automatic check.** axe in the browser, or in tests:

```ts
import AxeBuilder from "@axe-core/playwright";
const { violations } = await new AxeBuilder({ page }).withTags(["wcag2a", "wcag2aa", "wcag21aa", "wcag22aa"]).analyze();
expect(violations.map(v => `${v.id}: ${v.nodes.map(n => n.target).join(", ")}`)).toEqual([]);
```

Run it in every state: menu open, error shown, dark theme. "Incomplete" results need a person.

**3. The accessibility tree.** In DevTools or with `await page.locator("main").ariaSnapshot()`. Read it like a text: does every button have a name that makes sense by itself? "Button", "link" or "image 4823.png" are faults.

**4. Screen reader,** for anything built by yourself. NVDA is free on Windows. If you can't run one, say so.

**5. Zoom.** 200% text and 400% page at 1280 pixels: nothing cut off, no scrolling in two directions.

**6. Contrast** of text 4.5:1, of large text (from 24px, or 18.7px bold), icons, field borders and focus ring 3:1. Calculate it, including placeholder, disabled-looking but active text, and text on images.

## Structure

- `<html lang="en">`, and `lang` on passages in another language.
- One `h1`, then no skipped levels. Headings describe, and aren't used for size.
- `header`, `nav`, `main`, `footer`. Several `nav`s need an `aria-label`.
- "Skip to content" as the first link, visible on focus, on pages with a long menu.
- A title per page, "Invoices, Acme", also after navigation inside a single-page app. There move the focus to the `h1` (`tabindex="-1"`).

## Names

| Element | Name comes from |
|---|---|
| Field | `<label>` |
| Button with only an icon | `aria-label="Delete"`, and `aria-hidden="true"` on the SVG |
| Image with content | `alt`: what it says here, not "image of" |
| Decorative image | `alt=""`. If the attribute is missing, the file name is read |
| Link | Its text: "Report 2026 (PDF, 2 MB)", not "here" |
| Group, region | `aria-labelledby` pointing to the visible heading |

If there's visible text, the name must contain it, or speech control doesn't work. `aria-label` on a `div` or `span` without a role is ignored.

## ARIA

First rule: a native element beats ARIA. `<div role="button">` also needs `tabindex="0"`, Enter, Space, a disabled state and forced colours. `<button>` has it all. Wrong ARIA is worse than none.

What you do need often:

- `aria-expanded` on the button that opens something, on the button itself and not on the content
- `aria-current="page"` in the navigation
- `aria-pressed` for a toggle button, with the text unchanged: either the text changes or the state, not both
- `aria-invalid` and `aria-describedby` for errors
- `aria-live="polite"` or `role="status"` for messages. The element must exist empty beforehand. `role="alert"` only for urgent things
- `inert` for everything that's off screen or covered

Don't use `role="menu"` for navigation. It's for application menus with arrow keys. `aria-hidden="true"` on something focusable creates a silent tab stop.

For tabs, comboboxes, trees and grids follow the pattern in the ARIA Authoring Practices exactly, or take a tested library (React Aria, Radix, Base UI, Bits UI). Then test it all the same.

**Tabs** in short: `role="tablist"`, `tab` with `aria-selected` and `aria-controls`, `tabpanel` with `aria-labelledby`. Only the active tab has `tabindex="0"`, the others `-1`. Arrow keys switch, Tab goes into the panel.

## Focus

```css
:focus-visible { outline: 3px solid var(--focus); outline-offset: 2px; }
```

Never `outline: none` without a replacement. A `box-shadow` alone disappears with forced colours, so add `outline: 2px solid transparent`. Keep `tabindex` at `0` or `-1`. Positive values wreck the order.

Hide things: `hidden` or `display: none` for all. For screen readers only, a class that clips (`clip-path: inset(50%); position: absolute; width: 1px; height: 1px; overflow: hidden; white-space: nowrap`).

## New in 2.2

- Targets at least 24 by 24 CSS pixels, or with enough distance. 44 is more pleasant on touch.
- Everything done by dragging also works by clicking (buttons "up" and "down").
- The focused element isn't completely covered.
- Don't ask again in the same process for something already entered.
- Signing in without a memory puzzle: allow pasting and password managers.
- Help is in the same place on every page.

## Other frequent faults

- Colour as the only sign: required fields, chart lines, links in text. Add underline, shape or text.
- Movement: respect `prefers-reduced-motion`. Whatever moves for more than 5 seconds can be paused. Nothing flashes more than three times a second.
- Time limits can be extended.
- Video with captions, sound never starting by itself.
- Content on hover also appears on focus, can be reached with the mouse, and closes with Esc.
- Text in images.
- Toasts with an action that vanish after 4 seconds.
- `user-scalable=no` in the viewport tag.
- Windows high contrast (`forced-colors: active`): backgrounds and shadows disappear. Borders are needed where only colour showed the form, and SVG icons need `fill: currentColor`.

"Overlay" widgets that promise accessibility through one script don't repair anything. Advise against them.

## Report

Sort by consequence, not by rule number: blocks a task, makes it hard, unpleasant. For each finding give the place, who is affected and how ("With the keyboard the date can't be chosen, so nobody can book without a mouse"), the rule, and the fix as code. Fix shared components first, as one repair helps everywhere.

State what was tested, with which tools, and what wasn't. Don't write "WCAG compliant" after a scan without errors.
