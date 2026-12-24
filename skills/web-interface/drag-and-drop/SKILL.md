---
name: drag-and-drop
description: Design and build dragging for sortable lists, boards, file drops and resizable panels that works with mouse, touch and keyboard. Use when items should be reordered or moved by hand.
---

# Dragging that works for everyone

## Is it the right gesture?

Dragging is quick for those who know it's possible, and invisible to everybody else. It suits ordering a visible list, moving between a few visible places, dropping files, and setting sizes. For long distances offer "Move to…" instead. In every case provide a second way that needs only clicks, and one by keyboard, because some people can't drag at all.

## What the user should see

1. **Before.** A handle or a cursor that says it can be moved. On touch screens the handle is always visible.
2. **Picking up.** The item lifts a little. Don't make it so transparent that it can't be read.
3. **Moving.** The place where it'll land is open or marked with a line. Places that don't accept it say so before letting go.
4. **Letting go.** It settles quickly. The change is saved without a question, and can be undone.
5. **Changing one's mind.** Esc, or letting go outside, puts everything back.

If saving fails, return the item and say why. On a board the whole column accepts the card, including empty columns, which need enough height to be hit.

## Touch

The same finger movement scrolls the page. Separate the two: either a handle that only drags, or a short press before dragging starts. Never block scrolling on the whole list. Near the edge of a scrolling area the list moves on by itself.

If a tap on the item also does something, start dragging only after a small movement.

## Keyboard and screen reader

Focus the handle, pick up, move with the arrow keys, drop, or cancel. After each step announce the new position in words, such as "Oslo, position 2 of 5". The focus stays on the moved item.

## Choosing the technique

Look for a drag library the project already uses. Otherwise choose a maintained one with keyboard support for boards and nested lists. A single simple list can be written by hand with pointer events, which cover mouse, pen and touch alike. The browser's older built-in drag and drop is for files and for dragging between windows. It's unreliable on phones.

In component frameworks change the data and let the view follow. Moving elements directly in the page causes conflicts.

For files, show the target clearly while something is dragged over the window, and offer a normal file button and pasting too. Catch drops that miss the target, as the browser would otherwise open the file and leave the page.

Save a move as "A comes after B" instead of sending the whole order, so that two people sorting at once don't overwrite each other.

## Check

- One full move each with mouse, keyboard and emulated touch. Say so if no real touch screen was tried.
- To the first and the last place, and into an empty list.
- Cancel halfway.
- Scroll the page by swiping across the list.
- Many items: does it stay smooth?
- Reload. The order is still the new one.
