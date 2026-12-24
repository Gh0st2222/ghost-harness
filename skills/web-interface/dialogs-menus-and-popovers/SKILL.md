---
name: dialogs-menus-and-popovers
description: Build modals, dropdowns, tooltips and comboboxes with native dialog, popover and anchor positioning. Use for overlays, z-index fights, focus trapping or clipped menus.
---

# Dialogs, menus and popovers

The browser now does most of what overlay libraries did: stacking above everything, closing on Escape, returning focus. Hand-written `z-index: 9999` divs with a focus trap are the outdated way. If the project already has a component for this (Radix, Bits UI, React Aria), use that one instead of mixing in a second approach.

## Choose the element

| Need | Use |
|---|---|
| A decision or form that must be finished first | `<dialog>` with `showModal()` |
| Menu, date picker, filter panel, account card | `popover` (closes on outside click and Escape) |
| Message that stays until dismissed, toast | `popover="manual"` |
| Short text label for an icon button | `popover="hint"`, opened on hover and focus |
| Pick one of a fixed list | `<select>`, not a custom menu |
| Pick from a long or remote list while typing | combobox, see below |
| Section that opens in place | `<details>`, which isn't an overlay at all |

A modal interrupts, so ask whether the content could be a page or an inline section. Never open one dialog from another. Replace the content of the first.

## Modal dialog

```html
<button commandfor="rename" command="show-modal">Rename</button>

<dialog id="rename" aria-labelledby="rename-title">
  <form method="dialog">
    <h2 id="rename-title">Rename file</h2>
    <label>Name <input name="name" required autofocus></label>
    <button value="cancel" formnovalidate>Cancel</button>
    <button value="save">Save</button>
  </form>
</dialog>
```

```css
dialog { margin: auto; max-height: calc(100dvh - 2rem); max-width: min(32rem, calc(100vw - 2rem)); overflow: auto; }
dialog::backdrop { background: rgb(0 0 0 / .5); }
html:has(dialog:modal) { overflow: hidden; scrollbar-gutter: stable; }
```

- `showModal()` makes the rest of the page inert, puts the dialog in the top layer and returns focus on close. `open` as an attribute, or `show()`, does none of that. A dialog that sits behind other content or lets you tab out of it was opened that way.
- `<form method="dialog">` closes it and sets `dialog.returnValue` to the button's `value`. Read it in the `close` event, which also fires on Escape.
- `formnovalidate` on Cancel matters. Without it a required empty field stops people from leaving.
- `closedby="any"` also closes it on a click outside. Add it only when nothing can be lost. The example leaves it out, because a stray click would throw away the typed name.
- Resets such as Tailwind's remove the default `margin: auto`, and the dialog jumps to the top left corner. Set it yourself.
- Don't put `display: flex` on `dialog` directly. It overrides the closed state and the dialog is always visible. Use `dialog[open]` or an inner wrapper.
- Put initial focus with `autofocus` on the first field, or on the least harmful button when the dialog confirms a deletion.

## Menu or panel

```html
<button popovertarget="actions" id="actions-btn">Actions</button>
<div id="actions" popover>
  <button type="button">Duplicate</button>
  <button type="button">Delete</button>
</div>
```

```css
#actions {
  margin: 4px 0 0;
  inset: auto;
  position-area: block-end span-inline-end;
  position-try-fallbacks: flip-block, flip-inline, flip-block flip-inline;
  min-width: anchor-size(width);
}
```

- `popovertarget` connects the two for assistive technology and also makes the button the anchor, so no `anchor-name` is needed. For another anchor, set `anchor-name: --x` on it and `position-anchor: --x` on the popover.
- The third fallback flips both ways at once. Without it, a menu in the bottom right corner covers its own button.
- `inset: auto` and a changed `margin` are needed because the browser's own style centres popovers with `inset: 0; margin: auto`.
- Top layer elements aren't clipped by an ancestor's `overflow: hidden`, and `z-index` has no effect on them. Later opened is higher.
- Add `role="menu"` only if you also implement its keyboard contract: arrow keys, Home, End, type-ahead, and Tab closing the menu. Plain buttons in a popover are correct and simpler. A navigation dropdown is a list of links and never a `menu`.
- If an action removes the button that opened the menu, as deleting a row does, move focus to a neighbouring row. Otherwise it's lost and the next Tab starts at the top of the page.

## Tooltip

A tooltip holds a short plain text and nothing to click. Show it on hover after about 300 ms and on keyboard focus at once, hide it on Escape, and keep it open while the pointer is over it. If it names an icon button, put the name in `aria-label`. If it adds information, connect it with `aria-describedby`. Touch users never see it, so nothing essential goes there. The `title` attribute isn't a substitute: keyboard and touch users can't open it.

## Combobox

Use a library if one is present. If you write it, these parts are commonly missing:

- `role="combobox"` on the `<input>`, with `aria-expanded`, `aria-controls` and `aria-activedescendant` pointing at the highlighted `role="option"`. Focus stays in the input the whole time.
- Down opens and moves, Enter chooses, Escape closes first and clears second, and Tab keeps the typed text or the choice.
- Choose on `pointerdown` with `preventDefault()`, or the input's blur closes the list before `click` arrives.
- Drop answers that arrive for an older query, and announce the number of results in an `aria-live="polite"` element.

## Opening and closing animation

```css
[popover], dialog { opacity: 0; transition: opacity .15s, display .15s allow-discrete, overlay .15s allow-discrete; }
[popover]:popover-open, dialog[open] { opacity: 1; }
@starting-style { [popover]:popover-open, dialog[open] { opacity: 0; } }
```

Without `allow-discrete` on `display` and `overlay`, the closing half is cut off. `@starting-style` must come after the open rule, since both have the same specificity.

## Browser support, checked December 2026

`dialog` and `popover` are safe. `commandfor` works in all engines since December 2025. Anchor positioning, `popover="hint"` and `closedby` only reached all engines in December 2026. For older browsers, set `showModal()` from a click handler, and position with `@floating-ui/dom` behind `if (!CSS.supports("position-area", "block-end"))`. An unknown `popover` value behaves as `manual`, so give hints their own Escape handling.

## Check

Without a mouse: open, move, choose, close, and see focus return to the trigger. Then open the overlay near the bottom right corner of a 360px wide window, inside a scrolled container with `overflow: hidden`, and with twice the text. It should flip or scroll, not run off the screen.
