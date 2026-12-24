---
name: poster-layout
description: Compose a poster, flyer, cover or event graphic around one strong idea. Use when designing one. For feeds and link previews use social-media-images, for bleed and CMYK print-ready-files.
---

# Posters, flyers and covers

## Three distances

| Distance | Time | What must work |
|---|---|---|
| Across the street, or as a thumbnail | Half a second | One picture or one word |
| Two or three metres | Three seconds | What is it, when, where |
| Arm's length | As long as they like | Details, address, tickets, logos |

Sort every word from the user into these three lines *before* you design. More than one thing on the first level means nothing is there. If the text is too much, propose what to cut. Don't make it all smaller.

A flyer begins at the second level, as it's already in the hand. A book or album cover lives on the first, as a picture 100 px wide in a shop.

## Finding the picture

Write the message as a sentence: "A chamber concert in an old swimming pool." Then look for *one* image that contains both parts: a cello bow as a lane line, notes as swimmers seen from above. An image that shows only one half ("violin") is illustration, not an idea.

Means that carry a poster without a photo:

- **Type as the picture:** one word fills the sheet, cut off, tilted, repeated, bent by its meaning
- **One form, very large,** cut off by the edge
- **Scale:** something tiny in a large empty space
- **Repetition with one deviation**
- **Two colours overprinted** so that a third appears
- **A swap:** one thing looks like another

Make three small sketches as HTML or SVG at 300 px width, with grey areas and only the main text. Choose at that size. If it doesn't work small, details won't save it.

## Building it

- Margin: 5 to 8% of the short side. Text always inside, pictures boldly beyond the edge.
- Grid: 6 or 12 columns, 8 rows. All text on two or three common axes. Left-aligned is almost always stronger than centred.
- **Size contrast:** the largest text is 6 to 12 times the smallest. Three sizes, four at most.
- An active empty area belongs to it, at about a third of the sheet. Collect the space in one place, don't distribute it.
- The eye travels from the largest contrast downwards. Put date and place where it arrives.
- Combine related details into *one* block: day, time, place. Not in four corners.
- Tilt: all of it at the same angle, or nothing.

Minimum sizes for A2 and A3: details 14 pt or more, date and place 36 pt or more. A letter 1 cm tall can be read comfortably from about 3 m. A5 flyer: 8 pt minimum.

## Writing in the picture

Text on a photo needs a calm place in the photo. Choose or crop the picture accordingly. If that isn't possible: a solid area, or a darkening over the whole picture. No outlines, no glow, no half-transparent box right behind the letters.

Large headline: line height 0.85 to 1.0. Letters may nearly touch, but look out for collisions of descenders with accents and capitals below. Break by meaning: "Night of / the Moths", not "Night of the / Moths". Set the space between difficult pairs by hand.

Set the date so that it can't be misread: "Fri 13 March, 8 pm". Check the weekday against the calendar. Year only if it hangs long enough.

## Making it

HTML with CSS grid, in millimetres, printed as a PDF through Chrome, keeps text as text:

```css
@page { size: 303mm 426mm; margin: 0; }   /* A3 plus 3 mm bleed on each side */
html, body { margin: 0; }
.sheet { position: relative; width: 303mm; height: 426mm; overflow: hidden; }
.safe { position: absolute; inset: 21mm; }  /* 3 bleed + 18 margin */
h1 { font: 900 92mm/.86 "Archivo", sans-serif; letter-spacing: -.03em; }
```

```js
await page.goto(url, { waitUntil: "networkidle" });
await page.evaluate(() => document.fonts.ready);
await page.pdf({ path: "poster.pdf", preferCSSPageSize: true, printBackground: true });
await page.locator(".sheet").screenshot({ path: "preview.png" });
```

- Avoid `filter`, `backdrop-filter` and `mix-blend-mode` for print: the PDF gets bitmaps in screen resolution or unexpected results. Calculate such pictures beforehand in 300 dpi.
- Photos: pixels needed = millimetres ÷ 25.4 × dpi. A3 at 300 dpi is about 3508 × 4961. For A1 and larger 150 is enough.
- For the QR code: at least 2 cm, dark on light, 4 modules of quiet margin, short address, and next to it what happens. Test with a phone from the printout.

A single file for a home printer needs no bleed, but a white edge that's planned.

## Series

Fixed: grid, typeface, position of the date, one means. Variable: picture, colour, words. Design three of them at the same time, with the shortest and the longest title. If only one works, the system isn't right yet.

## Typical faults

- Everything medium-sized, nothing leads
- Centred stack: logo, title, picture, date, sponsors
- Three effects at once
- Logos of the sponsors larger than the place. In a row at the bottom, in one colour, equally large by eye
- Stock photo with a gradient over it
- Text too near the edge, or running exactly parallel to it by a hair
- Invented details: opening hours, prices, "doors open at 7". Ask

## Check

1. View it at 100 px width. What do you see first? Is it the message?
2. Blurred, and in grey: does the order remain?
3. Read every word against the user's text, letter by letter, including numbers, date with weekday, and address.
4. Turn it upside down: is the weight where you wanted it?
5. Hold it against two real posters from the field. Would it stand out beside them on a wall?
6. Print part of it at 100% on A4, and look from three metres.
