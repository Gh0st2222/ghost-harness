---
name: css-layout
description: Build page and component layouts that survive long text, missing content and any width, with grid, flex and container queries. Use for overflow, uneven cards, sticky or responsive problems.
---

# CSS layout that holds

Browser support is as of December 2026. Everything here without a note works in all current engines and has done for at least two and a half years.

## Grid or flex?

- **Grid** when the container decides the tracks: page regions, card lists, forms with aligned labels.
- **Flex** when the content decides: toolbars, tag lists, a button with an icon.
- **Neither** for running text. A block with `max-width: 65ch` is right.

Useful patterns:

```css
/* Cards that fill the row, without media queries and without overflow on small phones */
.cards { display: grid; gap: 1.5rem; grid-template-columns: repeat(auto-fill, minmax(min(100%, 18rem), 1fr)); }

/* Title, text and button line up across cards of different length */
.card { display: grid; grid-template-rows: subgrid; grid-row: span 3; gap: .5rem; }

/* Text column with some elements wider or edge to edge */
.article { display: grid; grid-template-columns: [full] minmax(1rem, 1fr) [text] minmax(0, 42rem) [text-end] minmax(1rem, 1fr) [full-end]; }
.article > * { grid-column: text; }
.article > .bleed { grid-column: full; }

/* App: fixed bars, only the content scrolls */
.app { display: grid; grid-template: auto minmax(0, 1fr) / 16rem minmax(0, 1fr); height: 100dvh; }
.app > main { overflow: auto; }
```

With `subgrid` the `gap` between cards also counts inside them, so set the card's own `row-gap`. `auto-fill` keeps empty columns, `auto-fit` stretches a few cards across the full width. A single card 1,200 pixels wide is usually unwanted.

## Something is too wide

Find it first:

```js
[...document.querySelectorAll("body *")].filter(e => e.getBoundingClientRect().right > document.documentElement.clientWidth + 1)
```

Then by cause:

1. **A flex or grid item doesn't shrink.** Its minimum is its content: `min-width: 0` on the item, or `minmax(0, 1fr)` instead of `1fr`. This is the most frequent reason, also for `text-overflow: ellipsis` that does nothing, and for scroll areas that don't scroll (`min-height: 0`).
2. **A long word, link or code:** `overflow-wrap: anywhere` on text from users. `break-word` doesn't reduce the minimum width inside flex and grid, `anywhere` does. For German and similar languages `hyphens: auto` with the right `lang`.
3. **`100vw`** includes the scroll bar. Use `100%`.
4. **Images, video, `pre`, tables:** `img { max-width: 100%; height: auto; }`. The other ones in a container with `overflow-x: auto`.
5. **Padding on `width: 100%`:** `box-sizing: border-box` for everything.
6. **Negative margins or a moved element:** `overflow-x: clip` on the section. Not `hidden` on `body`, which hides the fault and breaks `sticky`.

## `position: sticky` doesn't stick

- An ancestor has `overflow: hidden`, `auto` or `scroll`. Then it sticks to that one. `overflow: clip` doesn't have this effect.
- No `top`.
- The parent is only as tall as the element. In grid and flex, items get stretched, so the sticky one needs `align-self: start`.
- In tables put it on `th`, not on `thead` or `tr`, and give it a background.

## Heights

- Full height: `min-height: 100dvh`. `100vh` on phones is taller than what's visible, and `dvh` changes during scrolling, so for large hero areas use `svh`.
- Avoid fixed heights for anything containing text. Test with 200% text size.
- `height: 100%` works only if every parent has a height. Grid or `flex: 1` do it without.
- Sticky header over link targets: `html { scroll-padding-top: 5rem; }`.
- Room for notches: `viewport-fit=cover` plus `padding: max(1rem, env(safe-area-inset-left))`.

## Sizes that adapt

Prefer the container to the window, since the same card sits in a sidebar and in the main area:

```css
.panel { container: panel / inline-size; }
@container panel (width > 40rem) { .panel-body { grid-template-columns: 2fr 1fr; } }
```

The element with `container-type` can't query itself, only its descendants. With `inline-size` its own width must come from outside, or it collapses to zero.

Text: `font-size: clamp(2rem, 1.2rem + 3vw, 4rem)`. Always with a `rem` part, or zooming has no effect. Spacing likewise. Body text stays fixed at 1rem or a little more.

Breakpoints go where the layout breaks, not at device names. Most components need none.

## Alignment

- `gap` for distances between siblings, not margins. Outer distance belongs to the parent, not the component.
- `margin-inline: auto` centres and pushes: `margin-inline-start: auto` moves the last item in a toolbar to the end.
- Text beside an icon: `align-items: center` for one line. For several lines align the icon to the first: `height: 1lh` on the icon's box.
- Large headings look too low in buttons and labels: `text-box: trim-both cap alphabetic` (all engines since August 2026), as an extra.
- Logical properties (`padding-inline`, `inset-inline-start`) if right-to-left languages may come. Don't mix with `left` and `right`.
- Images in boxes: `aspect-ratio: 4 / 3; object-fit: cover`, and `object-position` for faces.
- Numbers in columns: `font-variant-numeric: tabular-nums`.

## Stacking order

`z-index: 9999` that doesn't help is caught in a stacking context: an ancestor has `transform`, `filter`, `opacity` below 1, `isolation`, `container-type` or `will-change`. Raise that ancestor among its siblings, or move the element out. Put `isolation: isolate` on components so that their inner values stay inside. For overlays use `popover` and `<dialog>`, which are above everything.

`position: fixed` inside an ancestor with `transform` or `filter` is positioned relative to that ancestor.

## Order of the source

`order`, `grid-area` and `row-reverse` change only the picture, not the order for keyboard and screen readers. Sort the HTML by meaning, and move only things for which it doesn't matter.

## Check

Look at screenshots at 320, 390, 768, 1024, 1440 and 2560 pixels, and slowly drag the window through all widths in between. Then fill in extreme content: a name of 60 characters without a space, an empty field, one item, 50 items, a missing image, text 40% longer as in German. Set the browser's text size to 200%. Run the search for overflowing elements at 320 pixels. It must return an empty list, except inside intended scroll areas.
