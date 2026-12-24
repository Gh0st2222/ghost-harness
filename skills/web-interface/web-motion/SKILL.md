---
name: web-motion
description: Add or fix animation - transitions, entering and leaving, layout changes, page transitions. Use when something should move. For lag use janky-interfaces, for stories told by scrolling scroll-stories.
---

# Motion on the web

## Does it need to move?

Good reasons: showing where something came from or went, bridging a change of layout, confirming an action, showing progress. No good reasons: decoration on something people see fifty times a day. Things triggered by the keyboard and used constantly (command palette, switching tabs, typing) shouldn't be animated at all.

| What | Duration | Curve |
|---|---|---|
| Hover, press, colour | 100 to 150 ms | `ease-out` |
| Menu, tooltip, small panel | 150 to 200 ms | `cubic-bezier(.2, 0, 0, 1)` |
| Dialog, side panel | 200 to 300 ms | the same |
| Large movement across the page | 300 to 400 ms | `cubic-bezier(.4, 0, .2, 1)` |
| Leaving | About two thirds of entering | `ease-in` or the same curve |

Entering starts fast and ends slowly. `ease-in` on entering feels sluggish. `linear` only for rotation and progress. Bouncing only for playful products, or after a throw with the finger.

Small distances: 4 to 12 px and scale from 0.96 are enough. A menu grows from its button (`transform-origin`), not from its centre. Several items: 20 to 40 ms apart, no more than about 6, then all the rest together.

## Entering and leaving in CSS

Works in all engines since August 2024:

```css
.pop {
  opacity: 1; translate: 0 0;
  transition: opacity .18s, translate .18s cubic-bezier(.2,0,0,1), display .18s allow-discrete, overlay .18s allow-discrete;
}
.pop:not(:popover-open) { opacity: 0; translate: 0 6px; }
@starting-style { .pop:popover-open { opacity: 0; translate: 0 6px; } }
```

For `<dialog>` use `[open]`, and style `::backdrop` in the same way with its own `@starting-style`. `@starting-style` must come after the normal rule, since it has no higher weight.

**Height to `auto`:** `interpolate-size: allow-keywords` works only in Chromium. For all browsers:

```css
.fold { display: grid; grid-template-rows: 0fr; transition: grid-template-rows .2s; }
.fold.open { grid-template-rows: 1fr; }
.fold > div { overflow: hidden; min-height: 0; visibility: hidden; transition: visibility .2s; }
.fold.open > div { visibility: visible; }
```

`visibility` keeps the closed content out of the tab order.

`transition: all` is a trap: it animates things you didn't mean, such as theme changes and focus rings. Name the properties. Only `transform` (with `translate`, `scale`, `rotate`) and `opacity` are smooth in every case.

## Moving to a new place

When an element changes position in the layout, use the View Transitions API. Within one page it works in all engines since October 2025, between pages since December 2026.

```js
function change(update) {
  if (!document.startViewTransition || matchMedia("(prefers-reduced-motion: reduce)").matches) return update();
  return document.startViewTransition(update);
}
change(() => list.append(list.firstElementChild));
```

```css
.card { view-transition-name: match-element; view-transition-class: card; }
::view-transition-group(.card) { animation-duration: .25s; }
```

- Each name may occur only once on the page at that moment, or the whole transition is skipped, with an error in the console. `match-element` gives names by itself within one document. For the way from a list to a detail page set the same name on both by hand.
- The page can't be used during the transition, so stay below 300 ms.
- `update` may be async, but the picture is frozen until it finishes. Load data first.
- In React use `<ViewTransition>` (19.3) with `startTransition`, in SvelteKit `onNavigate`.
- Between pages, on both of them: `@view-transition { navigation: auto; }`.
- If text looks squashed when the size changes: `::view-transition-old(x), ::view-transition-new(x) { height: 100%; object-fit: cover; }`.

For lists that change constantly or can be dragged, use the FLIP method: measure before, change, measure after, then `el.animate([{ transform: `translate(${dx}px, ${dy}px)` }, { transform: "none" }], { duration: 200, easing: "cubic-bezier(.2,0,0,1)" })`.

## Scrolling

Showing things on scrolling is overused. If at all, once per section and not per paragraph.

```css
@supports (animation-timeline: view()) {
  @media (prefers-reduced-motion: no-preference) {
    .reveal { animation: rise both linear; animation-timeline: view(); animation-range: entry 0% entry 60%; }
    @keyframes rise { from { opacity: 0; translate: 0 24px; } }
  }
}
```

Without support, everything is simply visible. That's the important part: **the normal state is visible.** Pages that start with `opacity: 0` and wait for a script are empty for search engines, printing, screenshots and after script errors. Never animate the largest element of the first screen in from invisible, since it delays the measured load time.

`animation-timeline` must stand after the shorthand `animation`, which resets it. Don't take over the scrolling speed.

## Interruptions

- Transitions can be reversed at any time, keyframe animations jump. Use transitions for everything that opens and closes.
- Don't wait for the end before accepting input. A menu must be usable from the first moment.
- Clean up in `el.animate(...).finished`, not in `setTimeout`. `transitionend` doesn't fire if the element is hidden or nothing changed.
- `fill: "forwards"` keeps overriding styles. Set the final value as a normal style, and animate towards it.

## Libraries

CSS and `element.animate()` cover most of it. Motion (formerly Framer Motion) for springs, gestures and shared layout in React. GSAP for complicated sequences. Don't add either for one fade.

## Reduced motion

```css
@media (prefers-reduced-motion: reduce) {
  ::view-transition-group(*), ::view-transition-old(*), ::view-transition-new(*) { animation: none !important; }
  .pop { transition: opacity .1s, display .1s allow-discrete, overlay .1s allow-discrete; }
}
```

Less movement doesn't mean no feedback. Replace sliding, zooming and parallax with a short fade. Ask in JavaScript as well, since `element.animate()` and libraries don't follow the media query by themselves. Stop videos and looping animations.

## Check

- Look at it at a tenth of the speed (Animations panel in DevTools). Jumps, wrong origins and flashes at the start or end become visible.
- Open and close quickly five times. No stuck state, no leftovers.
- Reduced motion on: everything reachable, nothing invisible.
- Scripts off, or print preview: all content is there.
- CPU slowed 4 times while recording: no long frames.
- Use it 20 times in a row yourself. If it becomes annoying, make it shorter or remove it.
