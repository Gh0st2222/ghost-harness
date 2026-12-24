---
name: shader-art
description: Create moving colour fields, distortions, noise, patterns and picture effects with shaders. Use for GLSL or WGSL, animated gradients, image transitions, or a shader that is black, banded or slow.
---

# Shader pictures

## Thinking in pixels

A shader answers one question for every pixel at the same time: what colour am I here and now? There's no drawing in order, and no memory of the neighbours. So think in fields: distance from something, angle, height, waves, noise. Then turn the field into colour.

Nearly every effect follows this path:

1. **Coordinates** (UV): centre them and correct for the aspect ratio, or circles become ovals.
2. **Bend space**: repeat, turn, mirror, shift by noise.
3. **Form**: distance to a shape (signed distance field), stripes, layers of noise (fbm).
4. **Edge**: anti-alias with a soft transition about one pixel wide (`smoothstep` with `fwidth`).
5. **Colour**: mix two to four chosen colours by the value of the form.
6. **Finish**: grain, slight darkening, contrast.

Build in this order, and show each intermediate result as grey. If you go for the finished picture at once, you won't find the mistake.

## Making it beautiful

Fields of noise are easy, so they look alike everywhere. What makes the difference:

- A chosen palette instead of rainbow colours from sine waves.
- Large quiet areas with detail in one place.
- Slow movement. Halve the speed, then halve it again.
- Noise that shifts other noise (domain warping) gives flowing, marbled forms.
- Two scales together: a large shape and a fine structure.
- A reason in the subject: heat, water, fabric, print, light through leaves.

With photos, small distortion suffices. For transitions, let one picture push the other away by brightness or noise instead of simply fading.

## When something is wrong

| What you see | Look for |
|---|---|
| Everything black | Error in compiling, values not passed on, picture not loaded yet, division by zero |
| All one colour | Values outside zero to one. Show them as grey |
| Stretched | Aspect ratio not considered |
| Stripes in gradients (banding) | Too few steps. Dither with a trace of noise |
| Flickering, jagged edges | Detail finer than a pixel. Soften or fade it out |
| Blocks or jitter after some time | Time value too large for `mediump` precision. Let it wrap round, or use `highp` |
| Fine on the computer, broken on the phone | Precision (`mediump`), or too much work |
| Colours too dark or pale | Conversion between sRGB and linear applied twice or not at all |

Print the compiler's messages, or you'll search in the dark.

## Speed

The work is number of pixels times steps per pixel. Draw soft effects at half the size and enlarge them. Nobody sees it. Few layers of noise, short loops, few accesses to pictures. Stop outside the view.

## Using it on a page

A still picture or colour gradient lies below as a replacement if the graphics card isn't available. With reduced motion, one frame is shown. Text on top needs contrast over the lightest and the darkest moment, so a calm area belongs in the design. Take the page's colours from its palette, so that it belongs there.

Shaders by others usually have licences. Write your own or check them.

## Check

- Wide, square and upright, on normal and sharp displays.
- Leave it running for a long time.
- Measure the time per frame at full size. If no phone was available for a test, say so.
- Take three stills at random moments. Is each one good?
- Look at the page without it. Does it lose anything? If not, leave it out.
