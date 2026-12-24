---
name: janky-interfaces
description: Fix lag in a page or app that has already loaded - slow typing, stuttering scroll or animation, poor INP. Use when clicks, scrolling or dragging feel slow.
---

# Lag in a loaded interface

At 60 Hz a frame has 16.7 ms, at 120 Hz 8.3. An answer to a click feels immediate up to about 100 ms, and INP counts as good up to 200 ms at the 75th percentile.

## Record it

Use a production build, since React and Svelte are several times slower in development. In the Performance panel of DevTools set the CPU to 4× slower, record only the one interaction that feels bad, and stop. For real users, the `web-vitals` package with its attribution build reports the element and the part of the delay.

A slow click has three parts:

| Part | Cause | Direction |
|---|---|---|
| Input delay | Another task is running: hydration, a timer, a third-party script | Find that task and split or move it |
| Processing | Your handlers and the rendering they start | Do less, or do it after the paint |
| Presentation | Style, layout and painting of a large page | Fewer or simpler elements |

For scrolling and animation, look at the frames track. Then tick "Paint flashing" and "Layer borders" in the Rendering tab.

In a flame chart, look for the long yellow (script) or purple (layout) block, and go down to the first function of your own.

## Typing or clicking is slow

1. **Too much is rendered.** In the React profiler turn on "Record why each component rendered". Usually state sits too high: a letter in a search field renders the whole page. Move the state into the field's component, or pass the heavy part as `children`.
2. **A heavy result follows each key.** Keep the field itself immediate, and let the result lag: `useDeferredValue(query)` with a memoised list, or a pause of 150 to 250 ms before filtering or requesting.
3. **Work before the feedback.** Show the change first, then calculate:

```js
button.addEventListener("click", async () => {
  button.setAttribute("aria-busy", "true");
  await new Promise(r => requestAnimationFrame(() => setTimeout(r)));   // lets the browser paint
  heavyWork();
});
```

4. **Long calculations.** Split into pieces of under 50 ms and yield between them with `await scheduler.yield()` (Chrome, Edge, Firefox; for Safari fall back to `setTimeout`). Above about 200 ms total, use a Web Worker. Passing large objects costs time as well, so transfer `ArrayBuffer`s.
5. **Layout forced in a loop.** Reading `offsetHeight`, `getBoundingClientRect()` or `scrollTop` after changing styles makes the browser calculate layout at once. The recording marks it as "Forced reflow". Read everything first, then write everything.

## Scrolling stutters

- A `scroll` handler that does work. Use `IntersectionObserver` or CSS (`position: sticky`, `animation-timeline: scroll()`).
- `wheel` and `touchmove` listeners that aren't passive block scrolling. Pass `{ passive: true }`, or set `touch-action` in CSS when you need the gesture.
- Too many elements. Above some 1,000 rows use virtual scrolling. For long articles or card lists, `content-visibility: auto` with `contain-intrinsic-size: auto 300px` is enough and keeps search in the page working.
- Expensive painting: `backdrop-filter`, large `box-shadow` and `filter: blur` on moving or fixed elements, `background-attachment: fixed`. Turn them off one at a time in the inspector and compare.
- Images decoded while scrolling: right size, `decoding="async"`.

## Animation stutters

- Animate only `transform` and `opacity`. `width`, `height`, `top` and `margin` need layout in every frame.
- CSS transitions and `element.animate()` on those two run on the compositor, and stay smooth while the main thread works. An animation in JavaScript that sets styles in `requestAnimationFrame` doesn't.
- In `requestAnimationFrame` calculate from the time passed in, not a fixed step. Otherwise it runs twice as fast on a 120 Hz screen.
- `will-change: transform` only shortly before and during the movement. On hundreds of elements it eats graphics memory and makes things worse.
- State changes in React or Svelte per frame are too expensive. Write to the element or a CSS variable directly.
- For dragging use pointer events with `setPointerCapture`, keep the latest position, and apply it once per frame.

## Canvas and WebGL

Redraw only when something changed. Put static layers on a canvas of their own. Set the size to CSS size times `devicePixelRatio`, limited to 2. Avoid `shadowBlur`, and `getImageData` on each frame.

## Desktop programs

The same rule: nothing over a few milliseconds on the UI thread. Files, network, databases and image decoding go to a worker, and the result comes back by message. In Win32, WPF and Qt a frozen window with "Not responding" means exactly that. For flicker on resizing use double buffering, and return non-zero from `WM_ERASEBKGND` if you paint everything yourself.

## Traps

- Optimising with `memo` everywhere: the comparison costs, and one unstable prop defeats it. Profile first.
- Measuring with the tools' own extensions active, or with a console that prints on every frame.
- A smooth animation of something that shouldn't be animated. 300 ms of movement before a menu can be used is lag too.
- `debounce` on the input itself, so that letters appear late.

## Check

Record the same interaction again with the same slowdown and compare the numbers: "keystroke to paint 310 ms to 38 ms at 4× slowdown, list of 5,000 rows". Try the largest realistic data, a real mid-range phone if there's one, and quick repeated input. Then check that late results don't overwrite newer ones, since deferring work makes that possible.
