---
name: textures-and-materials
description: Create seamless surface textures and materials - wood, stone, fabric, metal, stylised - with colour, roughness and relief. Use for 3D models, games, mockups or backgrounds with a material feel.
---

# Surfaces and materials

## Look before making

Take a real sample or photo and describe it at three distances. From afar: colour and patches. At arm's length: structure, joints, grain. Up close: pores, scratches, dust. A convincing texture has all three. Most artificial ones have only the middle one.

Then ask what happened to the material: how was it made, how is it used, where does water run, where do hands touch? Wear gathers at edges, dirt in hollows. Scratches everywhere evenly tell nothing.

## The parts of a material

| Part | Says | Typical mistake |
|---|---|---|
| Colour (albedo, base colour) | What it looks like in even light | Light and shadow already painted in |
| Roughness | Dull or shiny, and where | The same everywhere. This is the strongest means for realism |
| Relief (normal or bump map) | Small unevenness | Too strong, so everything looks like bark |
| Metal (metallic, metalness) | Yes or no, hardly anything between | Everything a little metallic |
| Height (displacement) | Real unevenness, visible in the outline | Used where relief would be enough |
| Shading in hollows (ambient occlusion) | Contact, depth | Painted into the colour as well, and so doubled |

All parts describe the same surface. A joint lies in the same place in colour, relief and roughness. So derive them from one common height drawing instead of inventing each one separately.

Relief looks inverted? Normal maps come in two conventions, OpenGL and DirectX, which differ in the direction of the green channel. Flip that channel, or choose the other convention. Only colour is a colour picture (sRGB). Load roughness, metal, normals and height as linear or non-colour data, or they're subtly wrong everywhere.

## Without seams

Make it repeat from the beginning, with patterns that close on themselves. With photos, shift by half and mend the seams that are now in the middle. Remove uneven lighting beforehand, as it shows as chessboard squares later.

Then look at a large area. Eye-catching knots and spots become patterns. Remove them from the basic texture, and add them separately and irregularly. Overlaying a large, soft variation in brightness hides the repetition best.

## Scale and sharpness

Fix how many centimetres one picture shows. Then bricks and planks match across all objects. Objects at the same distance have equally sharp textures. A blurred wall next to a sharp chair attracts attention. Sizes in powers of two are the rule for games.

## Stylised

Exaggerate the large form and leave out the fine noise. Few brightness steps, clear edges, slightly shifted hues in the shadow. Decide how much is painted and how much comes from the light, and do it identically for all objects.

## As a flat background

For web and print, one quiet layer suffices: paper, linen, plaster. Low contrast, no visible repeat, and light from the same side as the shadows on the page. Text on it has to stay readable.

## Check

- View it on a sphere and a flat surface, with the light moving.
- Tile it five by five and look from a distance.
- Look at each part alone in grey.
- Compare it with the real sample under similar light.
- Put it beside the project's other materials. Same scale, same style, same amount of dirt?
