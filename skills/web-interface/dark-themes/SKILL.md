---
name: dark-themes
description: Add a dark theme to an existing site or app - colours, images, theme switch, no white flash. Use for dark mode. To name and structure colours and sizes use design-tokens.
---

# Adding a dark theme

## 1. Can the code carry it?

Count hard-coded colours: `rg -o "#[0-9a-fA-F]{3,8}\b|rgba?\([^)]*\)|\b(white|black)\b" src --glob "*.{css,scss,tsx,svelte,vue}" | Measure-Object -Line`. If components use colours directly, first replace them with roles (`--surface`, `--text`, `--text-muted`, `--border`, `--accent`, `--on-accent`, `--danger`). The light theme must look exactly the same afterwards. Compare screenshots. Only then add dark values. Overriding each component under `.dark` never ends.

## 2. Colours

```css
:root {
  color-scheme: light dark;
  --bg:         light-dark(#f6f7f9, #111418);
  --surface:    light-dark(#ffffff, #1a1e24);
  --raised:     light-dark(#ffffff, #232830);
  --text:       light-dark(#1b1f24, #e4e7eb);
  --text-muted: light-dark(#59636e, #9aa4b0);
  --border:     light-dark(#d5dae0, #333a44);
  --accent:     light-dark(#0b62d6, #6aa9ff);
  --on-accent:  light-dark(#ffffff, #0b1220);
}
:root[data-theme="light"] { color-scheme: light; }
:root[data-theme="dark"]  { color-scheme: dark; }
```

`light-dark()` follows `color-scheme`, so one line switches everything, including scroll bars, form fields and the browser's own white background. It takes only colours. Shadows and images need a rule of their own.

- **Not pure black.** `#111` to `#1b1b1f`, perhaps with a trace of the brand's hue. Pure black makes white text shimmer, and leaves no room for shadows. It's fine as an extra option.
- **Text not pure white,** about `#e4e7eb`. Muted text at least 4.5:1 on the lightest surface on which it appears.
- **Height through brightness.** The nearer, the lighter: page, card, menu. Shadows are hardly visible, so add a thin border: `box-shadow: 0 0 0 1px #ffffff14, 0 8px 24px #0008`.
- **Accents lighter and less saturated.** A button of `#0b62d6` with white text can stay, but the same blue as link text on dark is unreadable. So you often need two values: fill and text. Light accents need dark text on them.
- **Status backgrounds:** no pale pink. A dark tint with light text: `#3a1a1c` with `#ffb3b3`. Or mix it: `color-mix(in oklab, var(--danger) 18%, var(--surface))`.
- Keep the *relations* from the light theme: if a border was barely visible there, it should be here too.

## 3. Everything that isn't a variable

Go through this list. It's what gets forgotten:

- Logos with dark text, icons with a fixed `fill`: `currentColor`, or two versions through `<picture>`, or toggled by `data-theme` if there's a switch
- Transparent PNG diagrams and screenshots: a light tile behind them (`background: #fff; padding: 1rem; border-radius: 8px`)
- Photos: slightly darker, `filter: brightness(.88)`. Don't invert
- Charts, maps, code highlighting, editors, embedded widgets, payment forms: their own settings
- Browser autofill makes fields pale yellow or blue: `input:autofill { box-shadow: inset 0 0 0 100px var(--surface); -webkit-text-fill-color: var(--text); }`
- `::selection`, focus ring, skeletons, placeholder text, disabled states
- Shadows that glow because they were light
- `<meta name="theme-color" content="#111418" media="(prefers-color-scheme: dark)">`, and change it on switching
- Emails, printing (always light: `@media print { :root { color-scheme: light; } }`), and social images

## 4. The switch without a flash

Three states: system, light, dark. "System" is the start. Store only a deliberate choice.

This goes into the `<head>` before any stylesheet, inline and without `defer` or `type="module"`:

```html
<script>
  try {
    const t = localStorage.getItem("theme");
    if (t === "light" || t === "dark") document.documentElement.dataset.theme = t;
  } catch {}
</script>
```

- If the page flashes white on loading, this script is missing, comes too late, or the framework sets the class only after start.
- With server rendering put `suppressHydrationWarning` on `<html>` in React. Better still, store the choice in a cookie and let the server write the attribute. Pages cached for everyone can't do that, so there you need the script.
- A strict security policy needs a nonce or hash for it.
- The switch shows its icon through CSS, not from a state that the server doesn't know.
- Follow other tabs: `addEventListener("storage", ...)`.
- Colours must not fade slowly when switching. Turn transitions off for one frame, or every element animates at a different speed.
- Changes of the system setting take effect at once if the choice is "system". With `color-scheme` that happens by itself. For charts listen to `matchMedia("(prefers-color-scheme: dark)")`.

In Tailwind 4: put the pairs into variables and use `@theme inline`, instead of writing `dark:` on every element. If you use `dark:` with a switch, you need `@custom-variant dark (&:where([data-theme=dark], [data-theme=dark] *));`.

Embedded pages (`iframe`) with a different `color-scheme` get an opaque background. Set the same one on both.

## Check

1. Screenshots of every page and state in both themes, side by side. Look at error, hover, focus, selected, disabled, empty, open menu and dialog.
2. Calculate contrast for each pair of text and surface used, in both themes. A script over the variables is quick, axe finds the rest.
3. Reload ten times with the network slowed: no white flash. Then with a dark system and light choice, and the reverse.
4. Search for remaining colours outside the token file, using the search from the beginning. Explain each one.
5. Look at it in a dark room at low brightness: do borders between areas remain visible?
6. Compare the light theme with the screenshots from before. It hasn't changed.
