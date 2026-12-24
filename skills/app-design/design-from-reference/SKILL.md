---
name: design-from-reference
description: Turn a mockup, screenshot, sketch or Figma design into a real interface, faithfully or in its spirit. Use when the user shows a picture and wants a screen like it.
---

# Building from a picture

## Copy or inspiration?

Find out what the reference is for, as it decides everything:

| The user has | Aim |
|---|---|
| Their own design | Match it exactly, and report where it can't work |
| A screenshot of their own product | Match, and use the existing components |
| Somebody else's site they like | Take the qualities, not the design itself |
| A rough sketch | Take the content and arrangement, design the rest |

For somebody else's work, name what makes it attractive: large type, much empty space, one strong colour, quiet movement. Build that with the user's own content, colours and pictures. Don't copy logos, illustrations, texts or the distinctive overall look.

## Read it before building

Look at the whole, then zoom into the parts, since small sizes can't be judged in a reduced picture. Write down:

- the order of attention: first, second, third
- the grid: columns, margins, which edges line up
- the spacing steps, usually multiples of one unit
- the type sizes and weights, only a few in good designs
- colours by role, not by place
- corners, lines, shadows
- which parts repeat, because those become components

Measurements in a picture may be doubled or tripled by the display's sharpness. Find something of known size, such as body text, to get the scale.

If you can't identify the typeface, choose one with the same proportions, and say so.

## Fill in what the picture doesn't show

A picture shows one width, one state and ideal content. Decide on the rest and tell the user about it: narrow and very wide screens, hover, focus, loading, empty, error, long names, missing pictures, a dark version. Follow the logic of the design. A new state should look as if the same person had drawn it.

If the project has a design system, use its nearest value instead of a one-off number. Small deviations are a sign that somebody measured wrong, in the picture or before.

If something in the design is a problem, such as unreadable contrast or tiny targets, build the closest usable version and point it out. Don't change it silently.

## Work from large to small

First the arrangement with real text, then type and spacing, then colour, and finally details. Comparing details before the large proportions are right wastes time. Use proper text, never text as a picture, and use the original image files if the user has them.

## Compare

Put the result and the reference side by side at the same size, then on top of each other. Look at one property at a time: edges, then type, then spacing, then colour. The usual differences are line height, text weight, letter spacing, icons that are slightly too large, and space inside buttons.

Then put the reference away and look at the result alone. Does it work with the user's content, or does it only resemble something?

## Check

- Same first impression when shown at small size?
- Every element of the picture is there, and nothing was invented?
- Does it hold at widths the picture doesn't show?
- Do the deviations have a reason, and does the user know about them?
