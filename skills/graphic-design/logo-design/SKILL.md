---
name: logo-design
description: Design a logo or wordmark from brief to final SVG files, with construction, small sizes and variants. Use for a new logo, brand mark or redraw.
---

# Designing a logo

## What's needed

Ask for, or find: the exact spelling of the name, what the company does in one sentence, where the logo appears most (app icon, shop sign, invoice, embroidery), and names of competitors. The most frequent place decides the form. For an app the mark at 32 px is what counts, for a restaurant the lettering on the door.

Which type?

| Type | When |
|---|---|
| Lettering only | Short, unusual name. Often the best choice for new companies |
| Letter mark plus name | Long name, or an app icon is needed |
| Picture mark plus name | The subject offers a simple, unmistakable form |
| Emblem | Clubs, breweries, crafts. Fails when small |

## Finding the idea

Write 15 to 20 words from the subject's world: tools, materials, movements, places, shapes of the letters. Look for *one* link between two of them: a letter that is also a tool, a gap that forms an arrow, a repetition that shows the process. Sketch 8 to 10 as rough SVG in black, 100 px in size, side by side on one sheet. Throw out whatever is on every third logo in the field: globe, swoosh, gear, light bulb, leaf, rocket, three people, speech bubble, hexagon, letter in a rounded square.

Show the user at most three, which differ in idea, each with the name beside it, in black, at large size and at 32 px. Add colour later, or the conversation will be about colour.

A logo needn't show what the company does. It should be simple, fitting and memorable. The meaning comes with use.

## Constructing

- `viewBox="0 0 96 96"` or another number divisible by many. Points on whole or half units, angles in families (0, 45, 90, or 30, 60), and one line width with at most one second.
- Final file: filled shapes, not strokes, since strokes scale differently in some programs. While designing, strokes are more comfortable.
- **Corrections by eye:** circles and points go 1 to 3% beyond the line of straight edges. Horizontal bars slightly thinner than vertical ones (about 5%). A triangle in a circle sits a little towards its heavy side: a play sign 5 to 8% to the right. The mathematical centre looks wrong here.
- Gaps at least as wide as half the line width, or they close when small.
- As few points as possible: at the extremes of curves, with horizontal and vertical handles. Transition from straight to curved without a kink. Circular corners on large forms look pasted on. A slightly longer curve is softer.
- Don't draw letters from nothing. Set the name in a suitable typeface, convert it to paths, then change one or two things: a cut, a joined pair, a common height. One special feature is enough.

**Lettering:** adjust the spacing pair by pair. Look at it upside down or blurred: are there holes or lumps? Typical ones: A next to V, T, W, and L next to T, and r next to n (reads as m). Usually tighten for large sizes. Capitals want a little more space.

```python
# Name as path, with the font's own kerning (fonttools and uharfbuzz)
import uharfbuzz as hb
from fontTools.ttLib import TTFont
from fontTools.pens.svgPathPen import SVGPathPen
from fontTools.pens.transformPen import TransformPen

def outline(path, text, tracking=0):
    font, face = TTFont(path), hb.Face(hb.Blob.from_file_path(path))
    buf = hb.Buffer(); buf.add_str(text); buf.guess_segment_properties()
    hb.shape(hb.Font(face), buf, {"kern": True, "liga": True})
    glyphs, order, x = font.getGlyphSet(), font.getGlyphOrder(), 0
    pen = SVGPathPen(glyphs, ntos=lambda v: f"{v:.1f}".rstrip("0").rstrip("."))
    for info, pos in zip(buf.glyph_infos, buf.glyph_positions):
        glyphs[order[info.codepoint]].draw(TransformPen(pen, (1, 0, 0, -1, x + pos.x_offset, -pos.y_offset)))
        x += pos.x_advance + tracking
    return pen.getCommands(), x - tracking, face.upem
```

The baseline is at y = 0 and letters go upwards into negative values, so the `viewBox` begins at about `-0.8 * upem`. The licence of the typeface must allow use in a logo and conversion. The OFL does.

## Mark and name together

Height of the mark from one to one and a half cap heights if it stands beside the name. The distance is about the width of a letter from the name. Align by eye to the middle of the capitals, not to the middle of the box. Line width of the mark similar to the stem width of the letters, or both look foreign to each other.

## Small sizes

Below about 32 px draw a separate version: fewer details, thicker lines, larger gaps, edges on whole pixels. For the app icon the mark usually fills 60 to 75% of the area. The full name doesn't belong in a favicon.

## Colour

Only when it works in black. One colour, at most two. Fix values for screen (hex) and as a suggestion for print. On dark ground it's rarely enough to invert: light shapes on dark look bolder, so slightly thinner. No gradient that carries the shape.

## Similar logos

Don't take over existing marks, even as "inspiration" from a named brand. Describe your result to yourself in words and search for that ("fox letter S logo") in an image search. Tell the user you can't offer a trademark search, and that they need one before registering.

## Deliver

```
logo/
  logo-horizontal.svg   logo-stacked.svg   mark.svg   mark-small.svg
  dark/   mono-black/   mono-white/
  png/    mark-1024.png  logo-horizontal-2000.png   (transparent)
  source/ with live text, and font name with licence
  usage.md: clear space, minimum size, colours, what not to do. One page
```

Every SVG: tight `viewBox`, no invisible leftovers, no `<text>`, no external references, `<title>` with the name.

## Check

- One sheet with the logo at 16, 32, 64, 256 and 1000 px, on white, black, the brand colour and a photo. Look at it as an image.
- Blur it (radius about 3% of the width). Is the shape still recognisable?
- Mirror it. Errors of balance stand out, and so do unintended forms. Read the lettering for unintended words.
- List what else the shape could be taken for. If something embarrassing is among it, start again. Suggest that the user shows it to a few people without explaining. If they miss the idea, that's fine so long as they'd recognise it again.
- Open the final SVG in a second program as well as the browser.
