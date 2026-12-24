---
name: print-ready-files
description: Prepare PDFs for a print shop - bleed, trim, CMYK, black text, resolution, fonts, checks. Use for business cards, brochures, stickers or a file the printer rejected.
---

# Files for a printer

## Ask first

Look at the printer's data sheet, or have the user send it. Its values beat everything here. Needed: final size, folding, paper (coated or uncoated), colours (4/0, 4/4, spot colours), bleed, PDF standard and colour profile. Many online printers accept RGB and convert it themselves. That's often better than a poor conversion of your own.

Defaults if nothing is known:

| | |
|---|---|
| Bleed | 3 mm on each side (USA: 1/8 inch) |
| Safe distance of text to the edge | 5 mm, for booklets 10 mm to the spine |
| Resolution at final size | 300 dpi, line drawings 1200 or vector, large posters 100 to 150 |
| Standard | PDF/X-4 |
| Profile | Coated: PSO Coated v3 (FOGRA51). Uncoated: PSO Uncoated v3 (FOGRA52). USA: GRACoL 2013 |
| Total ink | At most 300% coated, about 280% uncoated |
| Finest line | 0.25 pt positive, 0.5 pt negative |
| Smallest type | 6 pt black, 8 pt white on a colour |

## Black and white

- **Text and thin lines:** only black, `0/0/0/100`. Text made of four colours has coloured fringes if the plates shift by a tenth of a millimetre. This is the most frequent mistake, because RGB black often turns into a mix of all four inks when converted.
- **Large black areas:** rich black such as `60/40/40/100`, or they look dark grey. No text finer than 8 pt cut out of it.
- White means no ink, so the paper colour. On kraft paper or transparent film white must be a spot colour of its own.
- Grey: from black only, or it takes on a tint.

## Ways to a PDF

| Tool | What it can do |
|---|---|
| Chrome (`page.pdf`) | Good layout, but only RGB and no bleed box. For printers that accept RGB, or with rework |
| reportlab | Exact control: CMYK, spot colours, boxes. For cards, labels, tickets, simple layouts |
| Typst, LaTeX | Books and long documents |
| Scribus, Affinity, InDesign | When a person continues working on it. Full PDF/X export |

With reportlab:

```python
from reportlab.pdfgen import canvas
from reportlab.lib.colors import CMYKColor, CMYKColorSep
from reportlab.lib.units import mm
from reportlab.pdfbase import pdfmetrics
from reportlab.pdfbase.ttfonts import TTFont

W, H, B = 85 * mm, 55 * mm, 3 * mm
pdfmetrics.registerFont(TTFont("Text", "SourceSans3-Regular.ttf"))
c = canvas.Canvas("card.pdf", pagesize=(W + 2 * B, H + 2 * B), enforceColorSpace="CMYK", initialFontName="Text",
                  trimBox=(B, B, W + B, H + B), bleedBox=(0, 0, W + 2 * B, H + 2 * B))
c.setFillColor(CMYKColor(1, .7, 0, .1)); c.rect(0, 0, W + 2 * B, H + 2 * B, stroke=0, fill=1)   # up to the bleed
c.setFillColor(CMYKColor(0, 0, 0, 0));   c.setFont("Text", 9); c.drawString(B + 6 * mm, B + 6 * mm, "Ana Ruiz")
c.setFillColor(CMYKColorSep(0, .9, .85, 0, spotName="PANTONE 485 C"))
c.showPage(); c.save()
```

`enforceColorSpace` raises an error as soon as something isn't CMYK. Without `initialFontName` every page refers to Helvetica, which isn't embedded, and the printer rejects the file. TTF only, no OpenType with PostScript curves.

**Trim marks** only if the printer wants them. The boxes are enough, and marks inside the bleed end up on the product.

**Boxes added to a Chrome PDF** (page already includes the bleed):

```python
import pikepdf
b = 3 * 72 / 25.4
with pikepdf.open("poster.pdf") as pdf:
    for p in pdf.pages:
        x0, y0, x1, y1 = map(float, p.mediabox)
        p.trimbox = [x0 + b, y0 + b, x1 - b, y1 - b]; p.bleedbox = p.mediabox
    pdf.save("poster-print.pdf")
```

## Converting to CMYK

Only with profiles, never by formula (`im.convert("CMYK")` in Pillow uses one: black becomes 100/100/100/0, three full layers of ink and no black).

```python
from PIL import Image, ImageCms
im = Image.open("photo.jpg").convert("RGB")
out = ImageCms.profileToProfile(im, ImageCms.createProfile("sRGB"), "PSOcoated_v3.icc", outputMode="CMYK",
        renderingIntent=ImageCms.Intent.RELATIVE_COLORIMETRIC, flags=ImageCms.Flags.BLACKPOINTCOMPENSATION)
out.save("photo-cmyk.tif", icc_profile=open("PSOcoated_v3.icc", "rb").read(), dpi=(300, 300), compression="tiff_lzw")
```

If the source has a profile of its own (`im.info["icc_profile"]`), use that instead of sRGB. The FOGRA profiles are free from the European Color Initiative (eci.org), but have to be downloaded, so ask first.

Convert once, at the end, and keep the RGB original. Bright blue, green, orange and violet can't be printed in four colours. Show the user a preview converted back to RGB (a soft proof) *before* they order. If a colour must be exact, use a spot colour.

**Whole PDF** with Ghostscript, if it's installed: `gswin64c -dBATCH -dNOPAUSE -sDEVICE=pdfwrite -sColorConversionStrategy=CMYK -dProcessColorModel=/DeviceCMYK -sOutputFile=out.pdf in.pdf`. Check afterwards whether black text became pure black. By default it often doesn't.

## Special cases

- **Folded leaflet:** the panel folded inside is 1 to 2 mm narrower. Make a dummy from paper and number the pages.
- **Booklet:** number of pages divisible by 4. Deliver single pages in reading order. The printer arranges them.
- **Spine width** comes from the printer's calculator, not from an estimate.
- **Die line, varnish, foil:** own spot colour with the name asked for, set to overprint, as vector, on top.
- **Barcodes and QR:** pure black on white, as vector.
- **Overprinting:** black text on a colour overprints. White must never overprint, or it disappears.

## Check

`python scripts/check-pdf.py card.pdf --bleed 3 --dpi 300` in this folder (needs `pikepdf`) lists page sizes, boxes, colour spaces, fonts, image resolution and ink, and names problems. It can't see: text too near the edge, text in four-colour black hidden in an image, and whether a file really conforms to PDF/X. For the standard the user needs Acrobat Preflight or the printer's check.

Then:

1. Measure the size: the finished size, not the size with bleed.
2. Look at the PDF at 100% and 400%. Do backgrounds go right up to the bleed on all four sides?
3. Print at 100% ("actual size", not "fit") and cut. Can everything be read? Do front and back match the right way round?
4. Letter by letter: names, phone numbers, address, opening the QR code from paper.
5. For large runs or important colours recommend a proof from the printer. A screen doesn't show the final colours.
