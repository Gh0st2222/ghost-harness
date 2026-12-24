---
name: creative-tool-interfaces
description: Design editors where people make things - drawing, layout, video, audio, node or whiteboard tools - with canvas, tools, layers and properties. Use for any app with a canvas or timeline.
---

# Tools for making things

In a creative tool, the work is the interface. Everything else gets out of the way, and every action answers fast enough to feel like touching the thing itself.

## The parts

- **Canvas** in the middle with a neutral surface around it, so that colours aren't judged falsely. Greys without a tint.
- **Tools** in a narrow strip, few and always in the same place.
- **Properties** of the selection at the side. They change with what's selected. With nothing selected they show the document.
- **Structure**, such as layers, pages or a timeline, on the other side or below.

All panels can be hidden with a single key. Controls near the selection save long ways, but mustn't cover the work.

## Moving around

Zooming goes towards the pointer. Panning works with the space bar, the middle button and two fingers. There are quick ways to 100%, to fit everything and to fit the selection. The view never gets lost: if the canvas is empty at that spot, offer a way back.

Lines, handles and labels of the interface keep their size at every zoom level.

## Selecting and changing

- Click selects, Shift adds, dragging on an empty area draws a frame. Clicking again or double-clicking goes deeper into groups.
- Handles are larger than they look, and the pointer shows what will happen.
- Modifier keys do the same everywhere: one keeps proportions, one works from the centre, one copies while dragging.
- Snap to edges, centres and equal distances, with a line that shows what it snapped to, and a key to suspend it.
- Numbers can be typed, dragged and calculated with. Several selected objects show "mixed" where they differ.

The state *during* a movement shows the real result, not an empty frame.

## Undo and trust

Undo is the basis of experimenting. One movement is one step, however many small changes it consisted of. Selection comes back too, but zooming isn't a step. Save constantly without asking, keep older versions, and never lose work in a crash.

Work without destruction where you can: crops, effects and colour adjustments remain editable.

## For beginners and experts

Beginners need a good start: a template, sensible defaults, three visible tools. Experts need shortcuts, presets, repeating the last action and handling many things at once. Show the shortcut in the tooltip, so that one grows into the other.

Don't invent new gestures where the well-known programs in this field agree. Look at two or three of them first.

## Getting it out

Show what will be exported, at real size with format and file size. Remember the last choice. Offer copying to the clipboard as the fastest export.

## Check

- Make one complete, realistic piece in it from empty file to export, not a test rectangle.
- Undo thirty steps and go forward again.
- Try a very large document, a very deep zoom, and hundreds of selected objects.
- Work only by keyboard shortcuts. Pen and touch need the real device, so say if that is untested.
- Close it without saving and reopen.
