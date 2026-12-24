---
name: web-3d-scenes
description: Design and build 3D scenes on web pages with three.js or similar - models, camera, light, interaction. Use for product viewers, 3D heroes, configurators or a scene that looks flat or runs slowly.
---

# 3D on the web

## Does it need 3D?

3D pays off when people want to turn, open, configure or place something in a room, or when space itself is the subject. For a pretty object that only turns, a video or a picture is lighter and often looks better. Say so to the user before building.

## Look: light first

Untouched scenes look like demos: grey background, even light, plastic. In order of effect:

1. **Surroundings.** An environment map (HDRI) gives reflections and natural light. Metal and glass are nothing without it.
2. **One main light** from the side with a soft shadow, a weak one opposite, perhaps a bright edge from behind.
3. **Contact with the ground.** A soft shadow under the object, otherwise it floats.
4. **Material.** Roughness varies in real things. Slight unevenness and bevelled edges that catch the light do more than fine geometry.
5. **Camera.** A longer focal length for products, a wide one for spaces. Crop deliberately, and don't place the object small in the middle.
6. **Colour.** The background belongs to the page's palette. Check tone mapping and the output colour space, since wrong settings make everything grey or burnt out. Colour textures are sRGB, all others linear.

Use effects such as glow and depth of field sparingly, and last.

## Interaction

Turning needs a hint, such as a small movement at the start. Limit angle and distance, so nobody ends up inside or below the object. Let movement run out gently. On phones, scrolling the page must remain possible: turn only sideways, or start after a tap. Important information also exists as normal text and buttons outside the scene, for keyboards and screen readers.

## Models

Files for the web are small: reduce geometry, compress it, and choose textures no larger than visible. A few megabytes are already a lot. Common mistakes on import are scale, orientation, missing textures and turned-over surfaces, which look like holes. Check the licence of each model.

## Speed

- Draw repeated objects as instances of one mesh, and merge fixed parts that share a material. The number of draw calls counts more than the number of triangles.
- Every light with a shadow costs a pass. For unmoving things bake light and shadow into textures.
- Limit the pixel ratio, usually to 2. Three times as sharp is nine times the work.
- Draw only when something changes, and stop outside the view.
- Call `dispose()` on geometry, materials, textures and render targets when leaving, since three.js doesn't do it by itself.

Show a still picture of the scene immediately, load the 3D part afterwards, and keep the picture if the device can't cope or a user prefers less motion.

## Versions

These libraries change fast. Classes get renamed and removed within months, and examples on the web are often outdated. Look at the installed version, its own examples and its migration guide, and import everything from the same version.

## Check

- Compare a screenshot with a good product photo. What's missing: contrast, reflections, shadow, crop?
- Slow the processor down in the developer tools and watch the frame rate. That doesn't imitate a weak graphics chip, so ask the user to try a mid-range phone.
- Open and leave the page ten times. Does memory grow?
- Load it on a slow connection.
- Go through the page without the scene. Is everything still understandable?
