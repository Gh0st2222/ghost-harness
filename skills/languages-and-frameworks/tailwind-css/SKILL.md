---
name: tailwind-css
description: Style with Tailwind CSS 4 - CSS-first theme, renamed utilities, variants, dynamic classes, upgrading from 3. Use when a project has Tailwind or its classes have no effect.
---

# Tailwind CSS 4

Checked against Tailwind 4.3 (December 2026). First find the version: `@import "tailwindcss"` in a CSS file means 4, `@tailwind base` and a `tailwind.config.js` mean 3. In a version 3 project keep to version 3 forms.

## Setup

```ts
// vite.config.ts
import tailwindcss from "@tailwindcss/vite";
export default defineConfig({ plugins: [tailwindcss()] });
```

Other bundlers: `@tailwindcss/postcss` as the only PostCSS plugin. Using `tailwindcss` itself as a PostCSS plugin gives an error in 4. Autoprefixer and `postcss-import` aren't needed. Without a bundler: `npx @tailwindcss/cli -i in.css -o out.css --watch`.

There is no `content` list. Tailwind scans the project, but not what `.gitignore` names, `node_modules` or binary files. For classes in a shared package add `@source "../node_modules/@acme/ui";`.

## Theme in CSS

```css
@import "tailwindcss";

@custom-variant dark (&:where([data-theme=dark], [data-theme=dark] *));

@theme {
  --color-brand-500: oklch(0.62 0.19 255);
  --font-display: "Fraunces", serif;
  --breakpoint-3xl: 120rem;
  --radius-card: 0.875rem;
}

@theme inline {
  --color-surface: var(--surface);
  --color-ink: var(--ink);
}
:root { --surface: #fff; --ink: #1a1a1a; }
[data-theme="dark"] { --surface: #16181b; --ink: #ececec; }

@utility scroll-shadow { mask-image: linear-gradient(#000 85%, transparent); }
```

- The prefix decides which utilities appear: `--color-*` gives `bg-`, `text-` and `border-`, `--spacing`, `--text-*`, `--font-*`, `--shadow-*`, `--radius-*`, `--ease-*`.
- Use `@theme inline` when a token points to another variable that changes with the theme. With plain `@theme` it's resolved at the root, and nested themes don't change.
- To replace a default group, clear it first: `--color-*: initial;`.
- Without the `@custom-variant` line, `dark:` follows the system setting only.
- `@theme` must be at the top level, not inside a selector or media query.
- Values are ordinary CSS variables, so use `var(--color-brand-500)` in your own CSS instead of `theme()`.

## Names that changed from 3

Old names mostly still work but mean something else, so the page looks slightly wrong without an error:

| 3 | 4 |
|---|---|
| `shadow-sm`, `shadow` | `shadow-xs`, `shadow-sm` |
| `rounded-sm`, `rounded` | `rounded-xs`, `rounded-sm` |
| `blur-sm`, `blur` | `blur-xs`, `blur-sm` |
| `ring` (3px, blue) | `ring-3 ring-blue-500`. `ring` is now 1px in the text colour |
| `outline-none` | `outline-hidden` |
| `bg-gradient-to-r` | `bg-linear-to-r` |
| `bg-opacity-50` | `bg-black/50` |
| `flex-shrink-0`, `flex-grow` | `shrink-0`, `grow` |
| `!flex` | `flex!` |
| `bg-[--brand]` | `bg-(--brand)` |
| `first:*:pt-0` | `*:first:pt-0`: variants now read left to right |
| `grid-cols-[1fr,auto]` | `grid-cols-[1fr_auto]` |

Changed defaults: borders use the text colour instead of grey, so give each a colour. Buttons have the normal cursor. `hover:` applies only on devices that can hover. `<dialog>` has lost its centring margin.

To upgrade: a clean branch, Node 20 or later, `npx @tailwindcss/upgrade`, then compare screenshots of the main pages. It needs Safari 16.4, Chrome 111 and Firefox 128. With older browsers stay on 3.4.

## Classes without effect

Go through these in order:

1. **Composed names.** Tailwind searches the source for complete words. `bg-${color}-500` is never found. Map to full names: `{ danger: "bg-red-600", ok: "bg-green-600" }[kind]`. For values that are only known at run time use a variable: `style={{ "--w": pct + "%" }}` with `w-(--w)`. For a fixed list from a database: `@source inline("bg-{red,green}-600");`.
2. **File not scanned**, because it's ignored by git or lies outside the project: `@source`.
3. **Order.** `class="p-2 p-4"` isn't decided by the order in the attribute. When a component accepts `className`, merge with `tailwind-merge` 3.
4. **Unlayered CSS wins.** Tailwind's utilities are in a cascade layer, and any CSS outside a layer beats them, whatever its specificity. Put a reset or old stylesheet into `@layer base { }`.
5. **`@apply` in a Vue, Svelte or CSS module file** doesn't know your theme: add `@reference "../app.css";`. Better to use the variables directly.
6. Look at the generated CSS in the browser. If the class is there, it's a cascade problem. If not, it's a scanning problem.

## Writing it well

- Take values from the scale. `mt-[13px]` in three places is a missing token. Any whole or quarter number works without brackets: `w-17`, `mt-4.5`.
- Repeated markup becomes a component, not an `@apply` class. `@apply` is for HTML you don't control, such as rendered Markdown.
- `gap-*` on the parent instead of `space-y-*` and margins on children.
- `size-10` for `w-10 h-10`. `min-h-dvh` instead of `h-screen` on phones.
- Container queries are built in: `@container` on the parent, `@md:grid-cols-2` on the child.
- Style by state from the markup: `aria-expanded:rotate-180`, `data-[state=open]:block`, `group-hover:`, `has-checked:bg-blue-50`.
- Long truncated text in a flex row needs `min-w-0` on the item.
- For variants use the project's helper (`cva`, `tailwind-variants`), and don't add one for two variants.
- Sort classes with `prettier-plugin-tailwindcss` if the project has it.

## Check

Build for production and open the result, because the development server may have classes left over from earlier edits. Compare the CSS size: 10 to 40 kB compressed is normal. Look at the page in light and dark, at 360 and 1440 pixels, and at the focus ring of a button.
