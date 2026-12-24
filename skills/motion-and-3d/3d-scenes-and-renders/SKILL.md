---
name: 3d-scenes-and-renders
description: Model, light and render 3D scenes in Blender or similar, by hand or by script. Use for product renders, 3D illustrations, simple models, or renders that look plastic, noisy or lifeless.
---

# 3D pictures

## Plan it like a photo

Decide on the picture before modelling: subject, viewpoint, light, mood, format. Look at real photos of similar things. Put the camera in early, with simple blocks as stand-ins. Then you only model what's visible, and in the detail that the distance demands.

## Modelling

- Work in real sizes. Light, blur and simulated materials depend on it.
- Begin with simple bodies and refine step by step. Keep changes adjustable as long as possible instead of fixing them.
- Round every edge a little with a bevel. No real edge is perfectly sharp, and it's the small highlight there that makes things believable.
- Repeat with linked duplicates or instances, not full copies. One change then reaches all of them.
- Bring in irregularity: slightly turned, slightly different, not all spaced equally.
- Name objects and group them.

Styles with simple forms, such as clay, paper, toys or low detail, give better results by script than realistic people or animals.

## Light and camera

Light separately from materials: set everything to grey first, and arrange the light until the form is clear. A large soft main light from the side, a weak one opposite, and a bright edge from behind are a dependable start. Darkness is allowed. Reflecting objects need something to reflect: bright surfaces, a window, a sky, or an HDRI as the environment.

Longer focal lengths suit products and portraits, short ones rooms. A little blur in depth guides the eye, a lot of it makes things look like miniatures.

## Materials

Three things decide: colour, roughness, and whether it's metal. Pure white, pure black and full saturation hardly occur. Give roughness a subtle variation through fingerprints, wear or grain. Pay attention to the scale of textures, because wood grain as wide as a hand reveals the model at once.

## Rendering

Work with a fast preview, small and with few samples. Only at the end go large. Noise goes away with more light, larger light sources and denoising, not only with more samples. Check the view transform, which decides how brightness becomes screen colour. AgX and Filmic look natural but shift colours. For flat brand colours choose Standard, and remember that the scene's light still changes them.

Render with transparency if the background is to be set later, and keep an EXR with the full range of brightness for corrections.

## By script

Scripts are good for repetition, variants and exact arrangements. The programming interface changes between main versions, so check the installed version and ask the program for available names rather than writing from memory. Clear the start scene knowingly, never someone's work. Save the scene file along with the picture, so that people can continue by hand.

If the user has a scene open, look at what's there first and change only what's needed.

## Check

- View the render small. Is it clear what the subject is?
- Turn it grey: does the light describe the form?
- Look for floating objects, things that pass through each other, visible corners in round forms, and stretched textures.
- Compare with the photo from the beginning. What's the largest remaining difference?
- Is the scene file complete, with all textures, and can it be opened elsewhere?
