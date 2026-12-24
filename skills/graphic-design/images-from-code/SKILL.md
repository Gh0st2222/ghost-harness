---
name: images-from-code
description: Generate textures, backgrounds, wallpapers and data art with Python, canvas or SVG. Use for noise, gradients without banding or many image variants. For fabric repeats use pattern-design.
---

# Images drawn by code

## Tool

| Result | Take |
|---|---|
| Lines, forms, pattern that must scale | SVG written by a script |
| Fields, noise, millions of points, light | Python with NumPy and Pillow |
| Live in the browser, or interactive | Canvas 2D, WebGL for effects per pixel |
| Data as a picture | Either one, with the data file beside it |

## Rules for every generator

1. **Fixed seed** as a parameter: `rng = np.random.default_rng(seed)`. Put it in the file name, or a good result is lost for ever.
2. **Preview small, final large:** all measures as a share of the width, never in pixels. Test at 600 px, export at 6000. Noise and particle numbers must be scaled too, or the large picture looks different.
3. **Calculate at twice the size** and reduce with `LANCZOS` for smooth edges.
4. **Contact sheet:** 12 to 24 seeds in one picture. Choose from it, then refine. Judging a single one tells you nothing about the generator.
5. **Order inside chance.** Pure randomness looks like static. Grids with deviation, noise fields, minimum distances and few colours look designed.

## Building blocks

```python
import numpy as np
from PIL import Image

def fbm(h, w, cells=4, octaves=5, seed=0):
    """Soft noise, 0 to 1, repeats seamlessly on all sides."""
    rng, out, amp = np.random.default_rng(seed), np.zeros((h, w), np.float32), 1.0
    for _ in range(octaves):
        g = rng.random((cells, cells), dtype=np.float32)
        y, x = np.linspace(0, cells, h, endpoint=False), np.linspace(0, cells, w, endpoint=False)
        yi, xi = y.astype(int), x.astype(int)
        fy, fx = (t * t * (3 - 2 * t) for t in ((y - yi)[:, None], (x - xi)[None, :]))
        a, b = g[yi][:, xi], g[yi][:, (xi + 1) % cells]
        c, d = g[(yi + 1) % cells][:, xi], g[(yi + 1) % cells][:, (xi + 1) % cells]
        out += amp * ((a * (1 - fx) + b * fx) * (1 - fy) + (c * (1 - fx) + d * fx) * fy)
        amp, cells = amp / 2, cells * 2
    return (out - out.min()) / np.ptp(out)

def to_linear(hexes):
    c = np.array([[int(h[i:i + 2], 16) for i in (1, 3, 5)] for h in hexes]) / 255
    return np.where(c <= .04045, c / 12.92, ((c + .055) / 1.055) ** 2.4)

def colorize(v, hexes, seed=0):
    """Values 0 to 1 to a gradient, mixed in linear light, with dither against banding."""
    stops = to_linear(hexes)
    t = np.linspace(0, 1, len(hexes))
    rgb = np.stack([np.interp(v, t, stops[:, i]) for i in range(3)], -1)
    s = np.where(rgb <= .0031308, rgb * 12.92, 1.055 * np.maximum(rgb, 1e-9) ** (1 / 2.4) - .055) * 255
    rng = np.random.default_rng(seed)
    s += rng.random(s.shape) - rng.random(s.shape)
    return Image.fromarray(np.clip(np.round(s), 0, 255).astype(np.uint8))

h, w = 1000, 1600
warp = fbm(h, w, 3, 4, seed=7)
y = np.linspace(0, 1, h)[:, None]
colorize(np.clip(y * .8 + warp * .35 - .05, 0, 1), ["#0b1026", "#3b2c6b", "#c8567a", "#f7c58b"], 7).save("dusk-7.png")
```

**Contour lines** from such a field: `np.abs((v * 14) % 1 - .5) < .03`, with `octaves=2`, since more gives crumbs instead of lines. **Flow lines:** field value as an angle, `a = v * 2π`, and let points walk 50 to 200 small steps along it, ending when they get too near another line. **Even scattering:** Poisson disc (`scipy.stats.qmc.PoissonDisk`), much calmer than pure chance. **Growth pattern:** sunflower with angle `i * 2.399963` and radius `sqrt(i)`.

## Gradients without steps

Steps show in dark and slow gradients, since 8 bits have only 256 levels. Calculate in floats, then add noise of about ±1 level before rounding, as above. In CSS or SVG a grain layer with an opacity of 3 to 6% helps. Save as PNG or as JPEG or WebP from quality 90, because strong compression brings the steps back. GIF not at all.

Grey, dirty middle between two colours? Mix in linear light or OKLab instead of in hex values, or add a middle colour.

## Seamless tiles

Everything that leaves on one side comes in on the opposite one: draw each form nine times, shifted by the tile's width and height, or calculate distances modulo the size. The noise above does it by itself. Test: put 3 × 3 tiles together, and shift by half a tile. No visible seam *and* no striking form that repeats like wallpaper.

## Canvas in the browser

```js
const dpr = Math.min(devicePixelRatio, 2);
canvas.width = innerWidth * dpr; canvas.height = innerHeight * dpr;
ctx.scale(dpr, dpr);
const rand = (a => () => {                      // mulberry32
  a = (a + 0x6d2b79f5) | 0;
  let t = Math.imul(a ^ (a >>> 15), 1 | a);
  t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
  return ((t ^ (t >>> 14)) >>> 0) / 2 ** 32;
})(42);
```

`Math.random()` can't be given a seed, hence the small function. For movement `requestAnimationFrame` with time, not with frame numbers. Stop when it's off screen or movement should be reduced. Export: `canvas.toBlob`. Large areas above about 16,000 px a side fail silently, so render in tiles.

## From data to a picture

The picture remains true to the data: area proportional to the value, so radius by the root. Write down the mapping in one sentence ("angle = day, distance = temperature, colour = rain"). If you leave out data or smooth it, say so. Never add random points that look like data.

## Taste

- Three to five colours with set amounts, not a random hue per element.
- Large differences in size: a few large, some medium, many small.
- An empty area where the eye rests, and where text can stand.
- One effect. Noise plus glow plus grid plus particles is a screen saver.
- Purple-blue gradient blobs and glowing lines on black stand for "generated". Take the motif from the subject.

## Speed

NumPy operations on whole arrays, no loops over pixels. 6000 × 4000 in `float32` with three channels takes about 290 MB per array, so work in strips or reduce channels. For real loops use `numba`, or write a shader.

## Check

- Same seed twice gives the same file (compare hashes).
- Preview and final size look the same next to each other.
- Look at the final picture at 100% in three places: edges, dark areas, corners.
- For backgrounds: put real text on it, and measure contrast at the lightest and darkest place under it.
- File size: noise barely compresses. For the web put grain on as a small tile instead of into the picture.
