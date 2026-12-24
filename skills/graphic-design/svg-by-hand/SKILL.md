---
name: svg-by-hand
description: Write SVG code for illustrations, shapes and paths - curves, arcs, masks, gradients, text, optimising. Use when drawing in SVG or when a path, clip or viewBox looks wrong.
---

# Writing SVG by hand

## Setting up

Choose the `viewBox` so that you can calculate in whole numbers: `0 0 1200 800`, or centred with `-200 -200 400 400` for anything round. Plan the main lines as numbers first (margins, axes, centres), then the shapes. For anything regular, such as rays, scales and grids, let a script calculate coordinates instead of estimating them.

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1200 800" role="img" aria-labelledby="t">
  <title id="t">Harbour at night</title>
  <defs><!-- gradients, masks, symbols --></defs>
```

Without `xmlns` the file doesn't open by itself, though it works inside HTML. Without `viewBox` it doesn't scale. Later elements cover earlier ones, and there's no `z-index`.

## Paths

| Command | Meaning |
|---|---|
| `M x y`, `L x y`, `H x`, `V y`, `Z` | Move, line, across, down, close |
| `C x1 y1 x2 y2 x y` | Curve with two handles |
| `S x2 y2 x y` | Continues smoothly, first handle is mirrored |
| `Q x1 y1 x y`, `T x y` | Curve with one handle |
| `A rx ry angle large sweep x y` | Arc |

Lower case means relative to the last point. Smooth transition: the handle, the point and the next handle lie on one line.

**Quarter circle with curves:** handle length = 0.5523 × radius. From (r, 0) to (0, r): `C r,0.5523r 0.5523r,r 0,r`.

**Arcs:** `large` is 1 for more than 180°, `sweep` is 1 for clockwise. If the arc bulges the wrong way, flip `sweep`. A full circle with one arc isn't possible, because start and end coincide and nothing is drawn. Use `<circle>` or two halves: `M cx-r cy a r r 0 1 0 2r 0 a r r 0 1 0 -2r 0`.

```js
const P = (cx, cy, r, deg) => { const a = (deg - 90) * Math.PI / 180; return [cx + r * Math.cos(a), cy + r * Math.sin(a)].map(v => +v.toFixed(2)); };
const sector = (cx, cy, r, a0, a1) => `M${cx} ${cy}L${P(cx, cy, r, a0)}A${r} ${r} 0 ${a1 - a0 > 180 ? 1 : 0} 1 ${P(cx, cy, r, a1)}Z`;
```

0° is at the top here, clockwise.

**Curve through given points** (Catmull-Rom): for each piece from P1 to P2 with neighbours P0 and P3 the handles are `P1 + (P2 - P0) / 6` and `P2 - (P3 - P1) / 6`.

**Holes:** draw the inner shape in the opposite direction, or `fill-rule="evenodd"`.

**Organic shapes** need few points. 6 to 10 for a leaf, cloud or hill. If a curve looks lumpy, remove points instead of shifting them. For symmetrical things draw one half, and mirror it with `<use href="#half" transform="matrix(-1 0 0 1 1200 0)"/>` around x = 600.

## Transformations

Read from right to left: `translate(600 400) rotate(30) scale(2)` first scales, then rotates, then moves. Rotating around a point: `rotate(30 600 400)`. In CSS the origin is the corner of the `viewBox`, not the centre of the element, so add `transform-box: fill-box; transform-origin: center`.

Lines grow with `scale`. If not wanted: `vector-effect="non-scaling-stroke"`.

## Gradients

```svg
<linearGradient id="sky" x1="0" y1="0" x2="0" y2="1">
  <stop offset="0" stop-color="#0b1d3a"/><stop offset="1" stop-color="#3f5f8a"/>
</linearGradient>
```

- Values 0 to 1 refer to the bounding box of each element. For one gradient across several elements: `gradientUnits="userSpaceOnUse"` with real coordinates.
- A horizontal or vertical `<line>` has a box without height, so the gradient disappears. Here too `userSpaceOnUse` helps.
- Fading out: `stop-color` keeps the same colour, and only `stop-opacity` goes to 0. "transparent" gives grey edges in some programs.
- Gradients mix in sRGB. If the middle looks grey, add a middle stop with the colour you want.

## Clip and mask

- `clipPath`: hard edge, only the shape counts. `mask`: brightness times opacity, white shows, black hides.
- The area is limited by default to 120% of the bounding box. For large blurs or lines without height, set `x`, `y`, `width`, `height` with `maskUnits="userSpaceOnUse"`. The same goes for `filter` with cut-off shadows.
- Nothing visible? `id` misspelt, mask filled black, or the group is moved by `transform`, and the clip is moved with it.
- `id`s must be unique across the whole HTML page. Two SVGs with `id="a"` steal each other's gradients. Prefixes help.
- `display: none` on an SVG that contains the `defs` breaks gradients in some browsers. Use `width="0" height="0" style="position:absolute"`.

## Text

- Position by `text-anchor` (`start`, `middle`, `end`). Vertically use `dy=".35em"` for the middle, since `dominant-baseline` isn't supported everywhere outside of browsers.
- No line breaks. One `<tspan x="..." dy="1.2em">` per line.
- Measure with `getBBox()` or `getComputedTextLength()` in the browser, don't guess.
- In `<img>`, or on another computer, web fonts aren't loaded. Embed as `data:font/woff2;base64,...`, or convert to paths.
- Along a curve: `<textPath href="#arc" startOffset="50%" text-anchor="middle">`. The direction of the path decides which side the text stands on.

## Filters

Expensive, so small areas only. For soft shadows `feDropShadow`, or two or three transparent shapes. Grain with `feTurbulence`: `baseFrequency` 0.6 to 0.9, few `numOctaves`. Colours in filters are linear by default. If they look too light, set `color-interpolation-filters="sRGB"`.

## Making it small

`npx svgo in.svg -o out.svg --multipass -p 2`. Decimal places by scale: at a `viewBox` of 1200 one is enough, at 24 use two or three. Compare before and after as images. Repeated things go into `<symbol>` with `<use>`. If the file remains above some 200 KB, a bitmap is probably the better format.

## When nothing appears

1. Open the file by itself in the browser. It shows XML errors with a line number: unclosed tags, `&` instead of `&amp;`.
2. `getBBox()` of the element: is it inside the `viewBox`?
3. Search for `NaN` and `undefined`.
4. Set `fill="none" stroke="red"` on everything.
5. Fill set at all? Lines need `stroke`, and open paths get filled black by default.
6. Attribute or CSS? CSS wins over attributes.

## Check

Render at final size and at 25%, and open the picture. Also render with a second engine (`@resvg/resvg-js` or another program besides the browser). Differences reveal CSS and font features that don't exist elsewhere. For embedded use, put it on the page twice and look at whether both are right.
