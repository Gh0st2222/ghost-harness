---
name: font-pairing
description: Choose typefaces and set a type scale, with licences, loading and language support checked. Use for picking fonts, headings that look off or type for a brand.
---

# Choosing and combining typefaces

## Narrow it down before choosing

1. **What will be read?** Long text, interface, figures, a headline of three words. Each asks for something else.
2. **Which characters?** All languages of the content, plus €, −, ×, →, tabular figures, real small capitals if needed. This throws out half of the candidates.
3. **Licence and budget.** See below.
4. **What tone,** in a phrase that fits only this subject: "field notebook of a geologist", not "modern and elegant".

One family with several weights is usually enough. A second one needs a job: headlines, code or quotations. A third is nearly always too much.

## Text type

Must have: open shapes (c, e, a), large lower case letters, distinguishable `I l 1` and `O 0`, a real italic, at least regular and bold. Test sentence: `Illicit 1l0O rn m 8B 5S`. For interfaces also a medium weight and tabular figures (`tnum`).

## Pairing

A pair works when both share something and differ clearly in something else.

| Share | Differ |
|---|---|
| Skeleton (both round, or both narrow) | With and without serifs |
| Same designer or superfamily (Source Sans, Serif, Code, IBM Plex, Noto) | Class |
| Same era | Weight and width: heavy narrow headline, light wide text |

Two similar typefaces, such as two neutral sans serifs, look like a mistake. Set both in the same line and adjust the size until the lower case letters are equally tall: `font-size-adjust` (all engines since July 2024) does it in CSS.

Overused and therefore without character: Inter, Poppins, Montserrat, Roboto, Playfair Display with Lato, Space Grotesk. Not forbidden, but give a reason. Look instead in the same class: grotesques with more character, a sturdy text serif such as Source Serif 4, Literata or Newsreader, or a typewriter-like one for technical subjects. Don't recommend a font from memory without checking that it exists and what it can do.

## Sizes

Base times ratio: 1.2 for dense interfaces, 1.25 for normal pages, 1.333 to 1.5 for editorial pages and posters. Round to whole pixels. Leave out steps you don't need, so that neighbours differ clearly.

| Role | Size | Line height | Spacing |
|---|---|---|---|
| Small print | 13 px | 1.45 | +0.01em |
| Text | 16 to 18 px | 1.5 to 1.65 | 0 |
| Subheading | 20 to 24 px | 1.3 | −0.005em |
| Heading | 32 to 40 px | 1.15 | −0.015em |
| Large title | 56 px and more | 1.0 to 1.05 | −0.025em |
| CAPITALS, small | 12 to 13 px | 1.3 | +0.06em |

The spacing depends on the typeface. Those with an optical size axis (`opsz`) handle it themselves, so correct less. Print: text 9 to 11 pt, line height 1.25 to 1.4.

Bold isn't everything. Try size, colour or position first. Two weights that are 100 apart can't be told apart, 400 and 600 or 700 can. Light weights below 24 px are hard to read, and on dark grounds text looks bolder.

## Fine points

- Real characters: “ ” and ’, – for ranges, … as one character. By language: „so“ in German, « so » in French.
- `font-kerning: normal`, `font-variant-numeric: tabular-nums` in tables, `oldstyle-nums` only in running text.
- `text-wrap: balance` for headings, `hyphens: auto` with `lang` for narrow columns.
- No false bold or italic: `font-synthesis: none` shows at once which file is missing.
- Don't stretch or squeeze. If it has to be narrow, take a narrow cut.

## Licence

| Source | Usually |
|---|---|
| OFL (Google Fonts and others) | Web, print, app, logo free. Include the licence when passing on the file. After changing it, the reserved name mustn't be used |
| Fonts of the system (Segoe UI, SF Pro, Calibri) | Only as `font-family` on that system. Don't embed or upload |
| Commercial | Desktop, web, app and e-book are separate licences. Web often by page views |
| "Free" from collections | Often only for private use, sometimes stolen. Find the maker's page |

Name the font, source and licence in the delivery. In the EU, loading from Google's servers sends visitors' addresses to a third party. Hosting it yourself avoids that, and is faster too.

## Load on the web

```html
<link rel="preload" href="/fonts/text-var.woff2" as="font" type="font/woff2" crossorigin>
```

```css
@font-face {
  font-family: "Text"; src: url("/fonts/text-var.woff2") format("woff2");
  font-weight: 300 700; font-display: swap;
}
@font-face { font-family: "Text Fallback"; src: local("Arial"); size-adjust: 104%; ascent-override: 92%; descent-override: 24%; }
body { font-family: "Text", "Text Fallback", sans-serif; }
```

The second block prevents the jump when the font arrives. The values must be calculated for the font: size-adjust from the average width of both, and the others from `ascent / upem / size-adjust`. Next.js (`next/font`) and Fontaine do this.

- One variable file replaces about three or more single cuts.
- Cut down to the characters needed: `pyftsubset font.ttf --unicodes="U+0020-007E,U+00A0-00FF,U+0131,U+0152-0153,U+2013-2014,U+2018-201E,U+2022,U+2026,U+20AC,U+2212" --layout-features="*" --flavor=woff2 --output-file=text.woff2` (`fonttools` and `brotli`). For names of people from everywhere don't cut so far, or `ł` and `ő` appear in another font. In several files with `unicode-range` the browser fetches only what's needed.
- Target: under about 100 KB for the first screen. `crossorigin` is required on `preload`, even from your own server, or the file is loaded twice.
- For Chinese, Japanese and Korean use the system's fonts, or a service that divides the files.

## Look inside a font

```python
from fontTools.ttLib import TTFont
f = TTFont("font.ttf"); cmap = f.getBestCmap()
print(f["name"].getDebugName(13), [a.axisTag for a in f["fvar"].axes] if "fvar" in f else "static")
print("missing:", [c for c in "ÄÖÜßłőğžéñ€−→„“’" if ord(c) not in cmap])
print("features:", sorted({r.FeatureTag for r in f["GSUB"].table.FeatureList.FeatureRecord}) if "GSUB" in f else [])
```

## Check

- Set it with real content, never with "The quick brown fox": the longest heading, a full paragraph, a table, a button, a price, a name with accents.
- Render at real size on a normal screen at 100% scaling, on Windows, since fonts look thinner and rougher there than on a Mac.
- Blur your eyes: three levels should be clear.
- `document.fonts.check('16px Text')`, and in DevTools under Computed the font that's actually rendered.
- With a blocked font file the page remains usable and doesn't jump much.
