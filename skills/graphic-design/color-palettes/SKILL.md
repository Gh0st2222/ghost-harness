---
name: color-palettes
description: Build a colour palette from a brief or brand colour - ramps, roles, contrast, colour blindness, OKLCH. Use for choosing colours, tints and shades, or colours that clash.
---

# Building a palette

## Start from the use

Is it for an interface, a brand, a chart or an illustration? An interface needs mostly greys and one strong colour. A brand needs two or three colours that people remember. A chart needs colours that differ equally. One set rarely does all of it.

Take the starting colour from the subject: material, place, product, light at a certain time of day. "Trustworthy blue" fits every bank. Look at two or three competitors, and avoid their main colour if recognition matters.

Then set the amounts: about 60% quiet base, 30% second, 10% accent. A palette without amounts is only a row of swatches.

## Work in OKLCH

`oklch(L C H)`: lightness 0 to 1, chroma 0 to about 0.37, hue in degrees. Equal L looks equally light. In HSL yellow and blue both have "50%" and differ enormously, so ramps from HSL jump.

`scripts/ramp.py` in this folder makes a ramp from one colour, with contrast values (Python only, nothing to install):

```powershell
python scripts/ramp.py "#0b62d6" --name blue          # table with contrast
python scripts/ramp.py "#0b62d6" --name blue --css    # CSS variables
python scripts/ramp.py --contrast "#59636e" "#ffffff"
python scripts/ramp.py --cvd "#0072b2" "#d55e00" "#009e73"
```

The given colour stays exactly as it is, at the step nearest in lightness. Then correct by eye:

- **Yellow and orange** turn olive when dark. Shift the hue towards red by 10 to 25° in the dark steps.
- **Blue** turns violet when it gets lighter. Shift by 5 to 10° towards cyan.
- Light steps of saturated colours look dirty with too little chroma and sweet with too much. The script lowers it towards both ends.
- Chroma has a different limit for each hue and lightness. A bright, light blue doesn't exist in sRGB, and the browser cuts it off. The script reduces chroma instead, so that the hue stays.

**Greys:** pure grey beside a colour looks lifeless. Give it a chroma of 0.005 to 0.015 in the hue of the main colour. Warm grey with warm colours. Don't mix two different greys.

## Combining several hues

- **One hue plus grey:** safest, often enough.
- **Main colour plus accent:** hues 120 to 180° apart, very unequal amounts. Make one darker or duller, or they fight.
- **Neighbours** (30 to 60° apart): calm. They need a clear difference in lightness.
- **Lightness carries the structure.** Test: convert to grey. If everything becomes the same grey, the palette won't work, however beautiful its hues.

At least one very light and one very dark colour belong in every palette, for text and background. Four medium-bright colours can't be combined into readable text.

## Contrast

| Pair | At least |
|---|---|
| Body text on background | 4.5:1 |
| Text from 24 px, or 18.7 px bold | 3:1 |
| Field borders, icons, chart lines | 3:1 |
| Purely decorative | none |

In a ramp as above, step 600 usually passes on white, and 700 on step 50 and 100. Calculate it all the same. The usual failures: white text on yellow, orange, light green and turquoise (use dark text), grey placeholder text, and links on coloured areas.

A brand colour that's too light for text stays as it is for areas, and gets a darker brother for text. Don't quietly change the brand colour.

## Colour blindness

About 8% of men and 0.5% of women see red and green less well. The `--cvd` option shows for each pair how far apart they stay. Values below 8 get an exclamation mark. Solve it with lightness rather than hue: dark red and light green work, medium red and medium green don't. In every case add a second sign such as shape, label or pattern.

**For charts,** tested categories in this order (Okabe and Ito): `#0072b2`, `#e69f00`, `#009e73`, `#d55e00`, `#56b4e9`, `#cc79a7`, `#f0e442`, `#000000`. Yellow only for areas. For ordered values one hue from light to dark, or a ready scale such as viridis. Not the rainbow, since it creates borders that aren't in the data.

## From a photo

Reduce the image to 8 or so colours (`im.convert("RGB").resize((200, 200)).quantize(8).convert("RGB").getcolors()`), then choose by hand. The most frequent colours are nearly always brown and grey. Take one dark, one light and the one striking small area. Averages are muddy.

## Screen and print

Hex values are sRGB. P3 colours (`color(display-p3 ...)` or strong `oklch`) glow on newer screens and are cut off on others, so always give an sRGB value too. In print bright blue, violet, green and orange become noticeably duller. If the brand appears mainly in print, choose from printed swatches and set spot colours. Converting from hex to CMYK by formula is only an approximation, so say that.

## Deliver

A table with name, hex, OKLCH, role and allowed text colours, and for each colour its amount. Show the palette in use too: a small screen, poster or card made of only these colours. Swatches side by side say little.

## Check

1. Every pair in the table of allowed text colours, calculated and not estimated.
2. In grey: is the order of importance still clear?
3. `--cvd` for all colours that carry meaning side by side.
4. The main colour as a large area and as a thin line. Colours look lighter and duller when thin.
5. On a second screen, or on a phone.
6. Remove one colour. If nothing's missing, leave it out.
