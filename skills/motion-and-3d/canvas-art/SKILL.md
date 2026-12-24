---
name: canvas-art
description: Make living, interactive visuals in the browser - particles, flow fields, generative animation, pointer effects. Use for animated backgrounds, creative coding or an experience that reacts to the user.
---

# Living pictures in the browser

## From rule to picture

Good generative work has one simple rule with rich results, not many effects. Find it in the subject: swarming, growing, flowing, repelling, layering, weathering. Write the rule as one sentence: "Each line follows the wind and avoids the others." Then play with a few strong parameters.

Look at many results and select. Chance supplies variety, while you're responsible for the limits within which every result is good. Save the seed (the starting number of the random generator) with each picture, so that a good one can be made again. `Math.random()` takes no seed, so use a small generator that does.

## Making it look designed

- Limit the palette to four or five colours with clear differences in brightness, and spread them unequally.
- Mix sizes: a few large, more medium, many small.
- Leave areas empty. Evenly filled noise is a carpet.
- Compose. Chance needs a structure behind it, such as a centre, a horizon, a grid or a diagonal.
- Smooth randomness (Perlin or simplex noise) for movement and position. Pure randomness flickers.
- Let traces remain and fade slowly, which gives depth and calm.
- Avoid what everybody has seen: connected dots with lines, blue particles on black, green falling characters.

## Reacting to people

The picture should be attractive without anyone doing anything, and answer at once when somebody does. Pointer, touch, scrolling, time of day, sound or typed words can be inputs. Let the answer be larger or slower than the cause, with a slight delay and a soft overshoot, like a spring. That feels physical. Nobody reads instructions, so the first accidental movement must already show an effect.

Sound and camera only after a click, with the reason given.

## Choosing the technique

| Amount | Means |
|---|---|
| A few dozen shapes, sharp, clickable | SVG |
| Some thousands of simple things | 2D canvas |
| Tens of thousands, or effects over the entire area | The graphics card, via a 3D or shader library |

## Technical care

- Calculate with elapsed time (delta time), not frames, or else it runs twice as fast on quick displays. Limit the step after a pause.
- Draw at the device pixel ratio, but cap it at about 2, since very sharp phones otherwise calculate too much.
- On resizing, keep the picture and don't start it again.
- Reuse objects instead of constantly creating new ones.
- Stop when it's out of view or the tab is hidden.
- With reduced motion, show one beautiful still frame.
- As a background it must leave text readable, and clicks must go through.

## Check

- Create thirty versions with different seeds and view them together. How many are good? Tighten the limits until nearly all are.
- Watch for two minutes. Does it become boring, empty or overcrowded?
- Record a minute in the performance panel with the processor slowed down. Warmth and battery only show on a real phone, so leave that test to the user.
- Resize, switch tabs, return.
- Compare it with the subject. Would the same thing fit any other page? Then the rule isn't specific enough.
