---
name: svg-icon-sets
description: Draw a set of matching interface icons in SVG and export them for web and apps. Use for UI icons, favicons, app icons and .ico files. For a company mark use logo-design.
---

# A set of icons that belong together

## Draw or take?

Look first at what the project already uses. For common things (search, settings, bin) an existing set is nearly always better: Lucide, Tabler, Phosphor, Material Symbols, Heroicons, Fluent. Draw only what's missing, and in the same rules. Two sets on one screen are noticed at once, because of different line widths and corners. Check the licence, and keep the notice.

Brand logos don't come from an icon set but from the brand's press page, unchanged.

## Rules before the first icon

Write them down, for example like Lucide:

| Property | Value |
|---|---|
| Area | 24 × 24, drawing within 20 × 20 (2 px margin) |
| Line | 2, `round` ends and corners |
| Corner radius | 2 outside, 1 for small forms |
| Smallest gap | 2 |
| Angles | 0, 45, 90 |
| Key shapes | Circle 20, square 18, upright rectangle 16 × 20, wide one 20 × 16 |

The key shapes make icons of different form look equally large. A square of 20 looks bigger than a circle of 20.

```svg
<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" width="24" height="24" fill="none"
     stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">
  <path d="M5 4h10l4 4v11a1 1 0 0 1-1 1H6a1 1 0 0 1-1-1Z"/><path d="M8 4v5h6V4"/><path d="M8 20v-6h8v6"/>
</svg>
```

**Sharp edges:** a line 2 wide is centred on a whole number and covers two full pixels at 24 px. A line of 1 or 1.5 belongs on halves. At 20 px display a 24 grid is always slightly blurred. If the interface mostly uses 16 or 20 px, draw on that grid, with line width 1.5.

## Draw

1. List all the names and what they mean. One idea per icon, and the same thing always with the same sign: if "new" is a plus at the lower right, it's so in all of them.
2. Begin with three that differ most: one round, one angular, one with much detail. Set the rules by them, then draw the rest.
3. Use known pictures. A floppy disk for saving is old-fashioned but understood. Abstract ideas ("synergy") get text, not an icon.
4. Two or three shapes per icon. What can't be seen at 16 px doesn't belong in it.
5. Balance by eye: the same amount of black in all. Dense icons get thinner details or fewer of them.
6. Filled variants for "active" are drawn separately: fill the outer shape, cut the inner lines out in the background colour.

Arrows and lists for right-to-left languages are mirrored with CSS, not clocks, ticks or logos.

## Prepare the files

- `currentColor` instead of fixed colours, no `style`, no `id`, no `transform`.
- SVGO 4: `npx svgo -f icons/raw -o icons --config svgo.config.mjs`. Since version 4 `viewBox` and `title` stay by default.

```js
export default { multipass: true, js2svg: { indent: 2, pretty: true }, plugins: ["preset-default", "removeDimensions",
  { name: "convertColors", params: { currentColor: true } }] };
```

`currentColor: true` replaces every colour, so not for multicoloured icons.

**In the app:** as components that take only the needed icons, or a sprite: `<svg aria-hidden="true"><use href="/icons.svg#save"/></svg>` with `<symbol id="save" viewBox="0 0 24 24">`. No icon fonts: they fail with a blocked font, are read aloud as odd characters, and are blurred.

Give it an `aria-hidden="true"` beside text, and a name on the button if it stands alone.

## App icons and favicons

Another job: large areas, few lines, its own background. An interface icon with line width 2 disappears here.

For a website this is enough:

```html
<link rel="icon" href="/favicon.ico" sizes="32x32">
<link rel="icon" href="/icon.svg" type="image/svg+xml">
<link rel="apple-touch-icon" href="/apple-touch-icon.png">
<link rel="manifest" href="/site.webmanifest">
```

| File | Notes |
|---|---|
| `favicon.ico` | 16, 32 and 48 |
| `icon.svg` | May contain `@media (prefers-color-scheme: dark)` |
| `apple-touch-icon.png` | 180 × 180, opaque, no rounded corners, about 20 px margin |
| `icon-192.png`, `icon-512.png` | In the manifest |
| `icon-maskable-512.png` | `"purpose": "maskable"`, everything important in the central circle of 80% diameter |

**Windows `.ico`:** 16, 20, 24, 32, 40, 48, 64 and 256. The sizes in between are needed at 125 and 150% scaling. Draw 16 to 24 separately.

```python
from PIL import Image
sizes = [256, 64, 48, 40, 32, 24, 20, 16]
imgs = [Image.open(f"png/app-{s}.png").convert("RGBA") for s in sizes]
imgs[0].save("app.ico", sizes=[(s, s) for s in sizes], append_images=imgs[1:])
assert Image.open("app.ico").info["sizes"] == {(s, s) for s in sizes}
```

Without `append_images` Pillow reduces the largest one, and small sizes become mush. PNGs from the SVG: `new Resvg(svg, { fitTo: { mode: "width", value: 32 } }).render().asPng()` with `@resvg/resvg-js`, or with a browser screenshot and `omitBackground: true`.

Windows keeps old icons in a cache. If the new one doesn't show, rename the `.exe` or run `ie4uinit.exe -show` before you look for a mistake.

## Check

Build one HTML sheet with all icons at 16, 20, 24 and 48 px, on light and dark, each beside its name in the interface font. Take a screenshot and look at it as an image:

- Does one look darker, larger, lower than the rest? Squint.
- Are the edges at 16 px sharp? Enlarge the picture 8 times without smoothing.
- Cover the names. Can someone match them?
- Script: every file has `viewBox="0 0 24 24"`, only `currentColor`, the same `stroke-width`, no `NaN`, and coordinates within 1 to 23.
- Look at the app icon in the real place: tab, task bar, light and dark.
