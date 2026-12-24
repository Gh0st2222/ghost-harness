---
name: pixel-art
description: Draw pixel art - sprites, icons, portraits, small scenes - with a fixed grid, limited palette, clean lines and shading. Use for retro game graphics or pixel work that looks blurry, noisy or stiff.
---

# Pixel art

## Set the frame

Choose the size by what must be recognisable, and as small as possible: 16 pixels for simple objects, 32 for figures with a face, 64 for portraits or detailed enemies. All graphics in one project share one scale. A sprite enlarged to twice the pixel size beside a normal one destroys the look at once.

Work at real size and enlarge only for display, in whole steps and without smoothing. Never shrink a large picture and call it pixel art. It has to be redrawn or carefully corrected.

## Palette

Limit colours from the start: 4 to 8 for a small sprite, 16 to 32 for a project. Build ramps of three to five steps in which hue moves along with brightness, for example shadows towards blue and lights towards yellow. Share colours between ramps. Colours that differ by almost nothing should be merged.

## Shape and line

1. Fill the silhouette as one area. It must be recognisable alone.
2. Add the large areas of colour.
3. Decide the light, then shadow and highlight.
4. Details last, and only those that survive at real size.

Lines run in even steps. A curve goes 1, 1, 2, 3, 5 pixels and back, not 1, 3, 1, 4. Avoid corners where two pixels form an unwanted step, unless a line should be thick. Outlines can be black, coloured in a darker tone of the area, or missing on the lit side. Choose one manner for the whole project.

## Shading

Shade by form, in clusters of pixels rather than single dots. Single pixels look like dirt, except for deliberate sparkles, eyes and stars. Two common mistakes: shadow all round the edge towards a light centre, which makes a pillow, and bands of colour that follow the outline exactly in parallel.

Dithering, a chequered mix of two colours, suits large areas and old hardware looks. In small moving sprites it flickers.

Smoothing by hand with middle tones helps at steep steps in a curve. Use it inside a sprite, sparingly, and not at the outer edge if the background changes.

## Making it with code

Place pixels as a grid of characters with one letter per colour, which can be read and corrected like a picture. Write several versions, look at them enlarged and at real size, and correct by hand. Mirroring saves work for the front view, but then add asymmetry, such as a lock of hair, a bag or the light.

Save without loss, with hard transparency: a pixel is there or it isn't. Programs and websites like to smooth when enlarging, so turn that off where it's displayed.

## Check

- View it at real size on the real background. What is it?
- Fill it with one colour. Is the silhouette clear?
- Count the colours. More than planned means that soft edges crept in.
- Look for lone pixels and uneven steps.
- Put all sprites side by side. Same pixel size, light, outline and palette?
