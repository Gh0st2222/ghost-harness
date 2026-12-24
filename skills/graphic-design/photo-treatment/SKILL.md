---
name: photo-treatment
description: Crop, colour, sharpen, cut out, resize and batch-edit photos with Pillow or ImageMagick. Use for mixed photos that must match, duotones, product shots or web export.
---

# Editing photos by script

Checked with Pillow 13. Work on copies and write to a new folder. Always do the steps in this order: rotate, crop, exposure and colour, retouch, resize, sharpen, save.

## Open properly

```python
from pathlib import Path
from PIL import Image, ImageOps, ImageCms, ImageFilter, ImageEnhance
import io

def load(path):
    im = ImageOps.exif_transpose(Image.open(path))          # phone pictures lie on their side otherwise
    icc = im.info.get("icc_profile")
    if im.mode not in ("RGB", "RGBA"):
        im = im.convert("RGBA" if "transparency" in im.info or im.mode in ("LA", "PA") else "RGB")
    if icc:                                                  # P3 and Adobe RGB look dull or wrong without this
        im = ImageCms.profileToProfile(im, ImageCms.ImageCmsProfile(io.BytesIO(icc)), ImageCms.createProfile("sRGB"))
        im.info.pop("icc_profile", None)
    return im
```

Convert CMYK files through their profile before `convert("RGB")`. HEIC needs `pillow-heif`. RAW needs `rawpy`. 16-bit PNGs lose depth, so use another tool if that matters.

## Look before you do anything

Open every picture, or for many a contact sheet. Note what's wrong with *this* one: crooked, too dark, colour cast, distracting edge. Presets applied to all make half of them worse.

## Crop

- Straighten the horizon first: `im.rotate(-1.4, Image.Resampling.BICUBIC, expand=False)`, then cut the empty corners off.
- `ImageOps.fit(im, (1200, 800), Image.Resampling.LANCZOS, centering=(.62, .35))`. `centering` is the focal point, chosen for each picture by looking.
- People: don't cut at joints (neck, wrist, knee). Leave space in the direction they look or move.
- Rather cut boldly than leave a little of something at the edge.

## Exposure and colour

```python
import numpy as np

def levels(im, low=.5, high=99.5):
    a = np.asarray(im.convert("RGB"), np.float32)
    lum = a @ [.2126, .7152, .0722]
    lo, hi = np.percentile(lum, [low, high])
    return Image.fromarray(np.clip((a - lo) * 255 / max(hi - lo, 1), 0, 255).astype(np.uint8))

def curve(im, mid=1.0, contrast=0.0):
    x = np.linspace(0, 1, 256) ** (1 / mid)                  # mid > 1 brightens the middle
    y = x + contrast * (x - .5) * x * (1 - x) * 4            # contrast 0.2 to 0.6
    return im.point([int(round(v * 255)) for v in np.clip(y, 0, 1)] * len(im.getbands()))
```

- The same factor for all channels keeps the colours. `ImageOps.autocontrast` treats each channel separately and changes the colour of evening light. If it must be automatic: `preserve_tone=True`.
- Night, fog and snow *should* be dark or light. Don't stretch them.
- Colour cast: choose something grey or white in the picture, and multiply channels so that it becomes neutral. Without such a place leave it alone.
- Saturation at most +10 to 15% (`ImageEnhance.Color(im).enhance(1.1)`). Skin turns orange first.

**A series that fits together:** set one as the reference, and adjust the others in average brightness and colour temperature towards it. Then look at all of them side by side. One common step, such as the same slightly warm black, ties them together.

## Duotone

```python
def duotone(im, dark="#101a3c", light="#ffd9b0", mid=None):
    g = ImageOps.autocontrast(im.convert("L"), cutoff=1)
    return ImageOps.colorize(g, dark, light, mid)
```

It needs a dark and a very light colour. Two medium ones give mud. Good for unequal pictures in one series.

## Cutting out

| Subject | Way |
|---|---|
| Product on white or plain | Mask by distance from the background colour, flood fill from the corners |
| People, hair, complicated | A model, for example `rembg` (downloads a model of 100 MB and more at first use, so ask) |
| Straight edges | Draw a polygon by hand as a mask |

```python
from PIL import ImageDraw
def cut_plain(im, tol=28, soft=1.2):
    rgb = im.convert("RGB"); key = (255, 0, 254); w, h = rgb.size
    for p in [(0, 0), (w - 1, 0), (0, h - 1), (w - 1, h - 1)]:
        if rgb.getpixel(p) != key: ImageDraw.floodfill(rgb, p, key, thresh=tol)
    a = np.asarray(rgb); mask = Image.fromarray((~(a == key).all(-1) * 255).astype(np.uint8))
    mask = mask.filter(ImageFilter.MinFilter(3)).filter(ImageFilter.GaussianBlur(soft))
    out = im.convert("RGBA"); out.putalpha(mask); return out
```

Flood fill from outside doesn't touch white parts inside the product. `MinFilter` removes the light seam. Always look at the result on dark, light *and* a strong colour. A white fringe shows only on dark.

On a new background: shadow at the contact point, dark and narrow, then a wider, soft one. Direction of light and sharpness must match. Report to the user that it's a montage, if it could be taken for a real picture.

## Product pictures

Same direction of view, same size in the frame (80 to 85% of the area), same position of the base line, same white (`#ffffff` or the shop's own). Place them by the bounding box of the mask. Don't change the product's colour. Compare with the real thing or the original.

## Resize and sharpen

```python
small = im.resize((1600, round(im.height * 1600 / im.width)), Image.Resampling.LANCZOS, reducing_gap=3)
small = small.filter(ImageFilter.UnsharpMask(radius=.8, percent=70, threshold=2))
small.save("out.jpg", quality=82, optimize=True, progressive=True, subsampling="4:2:0")
```

- Sharpen only at the end, at the final size. Light seams along edges mean too much.
- Don't enlarge beyond about 150%. Missing detail doesn't come back. AI enlargers invent it, which is a problem for faces, text and evidence.
- With transparency: Pillow handles the edge correctly for `RGBA` on `resize`, but not on `rotate`, where dark seams appear. For that convert to `RGBa` and back.
- JPEG can't be transparent. Put it on a background first: `Image.alpha_composite`.
- Photos on the web: AVIF about 55 to 65, WebP 80. For text and screenshots PNG or lossless WebP.
- `save` drops the metadata unless you pass `exif=`. That removes the place where it was taken, which is right for the web. Keep the copyright note if the user wants it.

## A whole folder

```python
src, dst = Path("in"), Path("out"); dst.mkdir(exist_ok=True)
for p in sorted(src.iterdir()):
    if p.suffix.lower() not in {".jpg", ".jpeg", ".png", ".webp", ".tif", ".tiff"}: continue
    try: process(load(p)).convert("RGB").save(dst / f"{p.stem}.jpg", quality=82)
    except Exception as e: print("FAILED", p.name, e)
```

First three typical and the two most difficult pictures, look at them, then all. Two sources `a.png` and `a.jpg` would overwrite each other, so check for that.

ImageMagick, if installed, does the same in one line: `magick in.jpg -auto-orient -resize 1600x -strip -quality 82 out.jpg`. On Windows always `magick`, since `convert` is a system program for disks. `mogrify` overwrites the originals. Use `-path out`.

## Honest limits

Brightness, crop, colour and dust are editing. Removing people or things, changing bodies or faces, or putting someone in another place changes the statement. For press, evidence, before-and-after and property pictures don't do it. Tell the user clearly in other cases.

## Check

- Before and after side by side at the same size, and at 100% in three places.
- Number of files in equals out, and no `FAILED`.
- Contact sheet of the result: does one stand out?
- Pixel size, format, file size and colour mode by script.
- Skin, sky and known brand colours look natural.
