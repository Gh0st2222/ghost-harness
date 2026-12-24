---
name: game-tiles-and-maps
description: Design tilesets and tile maps - ground, edges, corners, variations, decoration - that join without seams and don't look repetitive. Use for 2D game worlds, level art or visible lines between tiles.
---

# Tiles and maps

## Decide the system first

- **Size.** Follows from the figure: how many tiles tall is it? One to two is common. All tiles use the same scale.
- **View.** From the side, straight from above, from above at an angle with visible fronts, or isometric. Don't mix them.
- **Light.** One direction for everything, usually from the top left.
- **Kinds of ground.** Start with two or three. Each pair that meets needs its own transitions, so the work grows quickly.

Check what kind of automatic joining the engine supports before drawing. Common sets have 16 pieces (joining by sides *or* corners) or 47 (both). Beginning with the 16 is sensible.

## Seamless ground

What leaves on the right must enter on the left. Draw across the border by shifting the picture by half, so the seams lie in the middle, and mend them there. Then lay out five by five copies. Everything that catches the eye, such as a stone, a bright spot or a dark line, becomes a pattern there. So keep the basic tile quiet, and give it variations of two kinds: many nearly identical ones, and a few special ones used rarely.

## Edges

Ground doesn't end in straight lines. Let grass hang over earth irregularly, but keep the point where it crosses the tile's border the same everywhere, or else the pieces won't fit. Draw the outer corner, the straight side and the inner corner first, then the rest from those. A small shadow under an edge gives height.

## Reading the map

The player must see at a glance what's floor, wall, danger and way. Separate them by brightness first. Floors are quiet and medium, walls clearly darker or lighter, and things to pick up are the most saturated. Decoration never looks like something that can be used.

## Building a map

1. Rough out the way with plain colours, and play it.
2. Large forms: water, cliffs, buildings.
3. Transitions and paths.
4. Decoration in groups, with empty areas between.
5. Landmarks, so that people don't get lost.

Break up the grid. Use objects larger than a tile, place decoration off the grid, lay large soft patches of shade or colour over several tiles, and avoid long straight edges. Nature isn't rectangular.

Separate layers for ground, decoration, objects, things in front of the figure, and collision. The figure passes behind a treetop but in front of the trunk.

## Lines between tiles

Thin lines while moving come from smoothing, from positions between pixels, or from missing space in the sheet. Turn smoothing off for pixel graphics, move the camera in whole pixels, and leave a border around each tile that repeats its edge colours.

## Check

- A large area of the basic ground: does a pattern show at a distance?
- Every transition once, inner corners and single tiles included.
- A map in grey: are way and wall distinguishable?
- Move the camera slowly in every direction and look for lines.
- Place the figure on every ground. Is it always visible?
