---
name: graphic-design
description: Create or edit graphics - logos, icons, posters, banners, social images, thumbnails, illustrations, diagrams, palettes and SVG or PNG assets. Use when the output is an image rather than an interactive interface.
---

# Graphic design

## Get the brief straight

Work out these points from the request and the files, and ask only about one that would change the whole design:

- What it has to communicate, in one sentence, and to whom.
- Where it will be seen, which sets size, format, safe margins and how small it must stay readable.
- What is fixed: exact wording, brand colors, logo, typeface, dimensions.

Copy supplied text exactly, including capitals and accents. Don't add slogans, dates or claims that nobody gave you.

## Find the idea

Think of three directions that differ in concept, not just color. For a coffee roaster those might be the roast curve as a line, a sack stencil, or a cup seen from above. The first idea is usually the one everybody has, so compare it honestly with the others. Choose the one that says the most with the least, and tell the user in a sentence why.

If the user asked for options, make them truly different and easy to compare at the same size.

## Compose

- **One focal point.** Decide what is seen first, second and third, and make the size differences large. A headline three or four times the size of the details reads as intended; one and a half times looks undecided.
- **A grid and real margins.** Line things up on a few shared edges. Empty space is part of the design, so don't fill it because it's empty.
- **Few ingredients.** Usually one or two typefaces, two or three colors plus neutrals, and one graphic device used with conviction.
- **Color by role.** Pick a dominant color, a supporting one and a small accent. Check that the design still reads in grayscale; if it doesn't, the contrast is relying on hue alone.
- **Type as image.** Tighten the spacing of large headlines, open it slightly for small capitals, and break lines by meaning. Correct by eye: round and pointed shapes must overshoot a little to look the same size as square ones.

The usual signs of a generic result are a gradient blob background, a glow on everything, a swoosh or globe for a company logo, centered text over a busy picture, and decoration unrelated to the subject.

## Kinds of work

**Logos.** Start in one color. The mark should be recognizable at 16px and still hold up large. Build it from simple geometry with consistent stroke widths and angles. Deliver a full version, a mark alone, and one that works on dark.

**Icons.** Design on a fixed grid, such as 24×24 with 2px padding, with one stroke width, one corner style and one cap style across the set. Align straight edges to whole pixels. At 16px, draw a simpler version instead of shrinking the big one. A Windows `.ico` should hold 16, 20, 24, 32, 40, 48, 64 and 256px.

**Posters, banners, social images.** Check the current size requirements of the place it will be posted, and keep key content away from edges that get cropped. View it at the size of a phone thumbnail.

**Diagrams.** Settle what the reader should understand, then give each box one meaning and each arrow one kind of relationship. Lay it out in one main direction with no crossing lines if possible, and label the arrows.

## Produce it

Prefer SVG for anything geometric or typographic, since it's editable and sharp at any size. HTML and CSS rendered to PNG by a headless browser works well for layouts with a lot of text. Use Python with Pillow for processing existing images. Work on a copy and keep the original file.

SVG details that often go wrong:

- Always set a `viewBox`. Work in round numbers and reuse shapes with `<defs>` and `<use>`.
- Text depends on installed fonts. For a file that will travel, convert text to paths or embed the font, and keep an editable copy.
- SVG text doesn't wrap. Break lines yourself, and measure the rendered width instead of estimating it.
- Give gradients, masks and clips unique ids, or they collide when several SVGs share a page.
- Draw complex organic subjects, such as faces, hands and animals, as simplified shapes. Attempts at realism in hand-written paths rarely work.

For PNG, export at the exact size needed and at 2× for screens, and confirm that transparency is real, not a white or checkered background. For print, ask for the printer's requirements, and use 300 dpi at final size with 3 mm bleed if there are none.

Check that fonts and images allow the intended use, and name anything that needs a license. Don't imitate an existing brand's logo.

## Look at it, then fix it

Render to PNG and open it. Reading the source tells you almost nothing about how it looks. View it at full size, at its smallest real size, and on the backgrounds it will sit on.

Check the spelling letter by letter, then alignment, edges, overlaps, contrast and balance. Ask what a person would say it is after two seconds. If the answer isn't the message in your brief, rework the composition instead of adjusting details. Expect two or three rounds.

Deliver the editable source and the exports with clear file names, and say which file is for what.
