---
name: svg-animation
description: Animate SVG drawings - icons, logos, illustrations, diagrams - with line drawing, morphing, moving parts and characters. Use for animated logos, icon feedback or living illustrations on a page.
---

# Animating SVG

## Prepare the drawing

Most problems come from drawings that weren't made for moving. Before animating:

- Give each part that moves its own group with a clear name.
- Complete what lies hidden behind other parts, since it'll become visible.
- Mark the points around which things turn: shoulder, hinge, wheel hub. State them expressly, as the default centre is often the corner of the whole drawing.
- Put the placing of a part on an outer group and the movement on an inner one. Otherwise they overwrite each other, and the part jumps to the corner.
- Automatic clean-up tools like to merge groups and delete names. Clean first, name afterwards.

## Which means for what?

| Wanted | Means |
|---|---|
| Hover, state change, simple loop | CSS |
| Several steps with a fixed order | The browser's animation interface or an animation library |
| Reacting to pointer or scrolling | A small script that sets values |
| Animation from After Effects | A Lottie player, if the file is worth its size |
| Must run as a picture file | CSS inside the SVG, without a script |

Use what the project has already before adding a library.

## Common movements

- **Line drawing itself**: only for lines, not for filled shapes. Suits signatures, routes and diagrams. Draw the lines in the order a hand would, and let fills fade in afterwards.
- **Morphing**: both shapes need the same number and kind of points in the same order. Similar shapes change nicely, a cat into a car becomes a crumpled mess. Often a quick shrink and grow works better.
- **Icon changes**: transform the parts that remain, such as three lines into a cross. Short, about a fifth of a second.
- **Moving along a path**: with the object turning in the direction of travel.
- **Characters**: a few large parts, joints overlapping as round ends. Blinking, breathing and a slight tilt of the head already suffice for life.
- **Diagrams**: show step by step what's being explained, and leave the finished picture standing.

## Good movement

Something happens in preparation, action and settling. Larger things move more slowly. Parts that hang together start slightly after each other. One main movement at a time.

A logo animation takes one to two seconds, ends exactly in the logo, and plays once and not at every page change. An icon that wobbles permanently is a distraction.

## Speed and consideration

Move, turn, scale and fade are cheap. Animated filters, blur, masks and long complicated paths aren't. Pause what's out of view. With reduced motion set, show the finished state at once, and make sure that the end state is complete there. Give the drawing a text alternative, and leave out decorative parts for screen readers.

## Check

- Play it at a tenth of the speed. Do joints come apart, or parts jump at the start?
- Trigger it quickly several times in a row and interrupt it.
- Place two copies on one page. Do they influence each other?
- View it in another browser, at small and large size.
- Show it with reduced motion.
