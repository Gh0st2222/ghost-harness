---
name: design-tokens
description: Turn scattered colours, sizes and fonts into named tokens and move components onto them. Use for a design system, theming, white-label brands or hundreds of hard-coded colours.
---

# From scattered values to tokens

## 1. Take stock

Count what's really used. Frequencies show the hidden system.

```js
// node count.mjs src
import { readFileSync, globSync } from "node:fs";
const tally = {};
for (const f of globSync(process.argv[2] + "/**/*.{css,scss,tsx,jsx,svelte,vue}"))
  for (const [, prop, val] of readFileSync(f, "utf8").matchAll(/([\w-]+)\s*:\s*["']?([^;"'{}\n]+)/g)) {
    const kind = /radius/i.test(prop) ? "radius" : /shadow/i.test(prop) ? "shadow" : /font-?size/i.test(prop) ? "size"
      : /margin|padding|gap/i.test(prop) ? "space" : /color|background|border|fill|stroke/i.test(prop) ? "color" : null;
    const pattern = kind === "color" ? /#[0-9a-f]{3,8}\b|(?:rgb|hsl|oklch)a?\([^)]*\)/gi : /-?[\d.]+(?:px|rem|em)\b/gi;
    if (kind) for (const v of kind === "shadow" ? [val] : val.match(pattern) ?? [])
      ((tally[kind] ??= {})[v.toLowerCase().trim()] ??= 0, tally[kind][v.toLowerCase().trim()]++);
  }
for (const [k, t] of Object.entries(tally)) console.log(k, Object.entries(t).sort((a, b) => b[1] - a[1]).slice(0, 25));
```

A typical result is 47 greys, of which 8 cover 90%. Show the user this list with a proposal: what stays, what merges with what.

## 2. Two layers, sometimes three

```css
:root {
  /* 1. Palette: what exists. Components never use it. */
  --blue-600: oklch(0.55 0.19 256);
  --gray-900: oklch(0.24 0.01 256);
  --space-4: 1rem;

  /* 2. Roles: what it's for. Components use only these. */
  --color-text: var(--gray-900);
  --color-action: var(--blue-600);
  --space-inline-control: var(--space-4);
}
```

A third layer per component (`--button-bg`) only where a customer or theme must change a single component. Otherwise it's a second name for the same thing.

**Names by role, not by look:** `--color-danger`, not `--red`. `--color-text-muted`, not `--gray-light`. In a dark theme `--white` that's black is embarrassing. Scheme: property, role, variant, state: `color-action-hover`, `color-surface-raised`.

Test a name with two questions: does someone else know, without looking, when to use it? Does it remain true if the brand becomes green?

## 3. How many

| Group | Amount |
|---|---|
| Surfaces | 3 to 4: page, card, raised, sunken |
| Text | 3: normal, muted, on accent |
| Borders | 2: quiet, strong (fields need 3:1) |
| Action | normal, hover, pressed, and quiet background |
| Status | 4 kinds, each with background, border, text |
| Spacing | 8 to 10 steps: 4, 8, 12, 16, 24, 32, 48, 64, 96 |
| Type | 6 to 8 **complete styles** (size, line height, weight, spacing), not single sizes |
| Radii | 3 plus round |
| Shadows | 3 |
| Duration, z-index | 3, and 4 to 5 with names |

Each surface with its text as a pair (`--color-action` and `--color-on-action`), and contrast is checked per pair.

Inner radius = outer radius minus padding, or nested corners look wrong. Calculate it: `calc(var(--radius-card) - var(--space-2))`.

## 4. Rounding without surprises

Merging values changes the look. Decide on a limit: colours closer than about 0.02 in OKLab (hardly visible) and lengths within 1 px may be merged without asking. Everything beyond goes on a list for the user. Off-by-one values such as 15 px often stem from accident. But 1 px differences beside a border may be on purpose.

## 5. Convert

1. Put the tokens in, with the *old* values. Nothing changes visibly.
2. Take screenshots of all important pages and states as a reference.
3. One component or folder at a time: replace values by role. **Not by search and replace over the whole project:** the same `#fff` is a surface here, text there, and an icon elsewhere.
4. Compare after each step. Deviations are wanted and on the list, or they're faults.
5. Merge similar values afterwards, as a separate step, with the user's approval.
6. Close the door: a lint rule against raw values (`stylelint-declaration-strict-value`, or `eslint` with a pattern for `#...` in `className`), first as a warning, then as an error.

Leave exceptions as they are if they really occur once, such as an illustration. Not everything is a token. If a value appears once, giving it a name is only a detour.

## Where the source lives

- **One platform, one repository:** CSS variables are the source. No tool. In Tailwind 4 `@theme` serves as such, and `@theme inline` for roles that change with the theme.
- **Several platforms or Figma:** a JSON file in the format of the Design Tokens Community Group, translated by Style Dictionary (5.x reads it):

```json
{
  "color": {
    "$type": "color",
    "blue": { "600": { "$value": "#0b62d6" } },
    "action": { "$value": "{color.blue.600}", "$description": "Buttons and links" }
  }
}
```

With `outputReferences: true` the relation between the layers remains in the CSS. Generated files carry a note at the top and aren't edited by hand.

## Several brands or themes

Only the role layer changes: `[data-brand="b"] { --color-action: ...; }`. Components know nothing of it. If a brand needs `if (brand === "b")` in a component, a token is missing, or it's a different component.

For brand colours that customers choose freely, calculate the rest: text on it through `contrast-color()` (all engines since April 2026, black or white) or in code, hover through `color-mix(in oklab, var(--brand) 88%, black)`. Check that the colour can also be read as text on your surface. If not, use it only as a fill.

Variables with a reference are resolved where they're declared. If `--color-action: var(--blue-600)` is on `:root` and a nested area only changes `--blue-600`, nothing happens there. Declare the role again in the theme's selector.

## Documentation

One page that's generated from the tokens: every colour with name, value, contrast and use, all type styles, all spacing. Plus do and don't in one sentence for each role. Mark deprecated tokens, and remove them after a deadline: `--old: var(--new); /* until 3.0 */`.

## Check

- The count from step 1 again: raw values in components near zero. Report both numbers.
- Change the action colour to pink in one place. Everything that should change does, and nothing else.
- Set each token to a garish colour, one after another, and search for unused ones.
- Screenshots before and after: only the agreed differences.
