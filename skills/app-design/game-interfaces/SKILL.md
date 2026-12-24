---
name: game-interfaces
description: Design game menus, HUDs, inventories, prompts and feedback for mouse, controller and touch. Use for health bars, pause menus, title screens or a game screen that is cluttered or unreadable.
---

# Interfaces for games

## What must the player know right now?

Sort every piece of information before drawing it:

| Needed | Where |
|---|---|
| Within a split second: danger, health, aim | At the character or near the centre, shown by shape, colour, sound and movement |
| Every few seconds: ammunition, cooldowns | At the edge, always in the same corner |
| Now and then: goal, map, money | At the edge and small, or on a button press |
| For planning: inventory, skills, quests | On its own screen |

Show things when they change and hide them otherwise. Consider letting the world itself speak: a limping character, a cracked shield, a light on the weapon. It's more immersive, but only if it's just as clear.

## Readable in motion

The background changes constantly, so text and symbols need their own contrast through an outline, a shadow or a plate. Test on the brightest snow and the darkest cave. Distinguish by shape first and colour second. Numbers that change need digits of equal width so they don't wobble.

Decide the viewing distance. Text that reads well at a desk is too small on a television or a handheld. Offer a text size setting, and keep everything away from the outer edge of the screen.

## Feedback

Each action by the player gets an answer at once: a sound, a flash, a small movement. Strength follows importance, so that a critical hit differs from an ordinary one. Loss is shown with a delay, where the bar drops at once and a paler remainder follows, letting the player see how much it was. Combine many small messages into one.

## Menus

- Title screen: continue comes first if there's a saved game. The first start leads quickly into the game.
- Pausing is always possible, also in cut scenes, and the settings can be reached from there.
- With a controller something is always selected, clearly visible, and moves in the direction pressed. Closing a menu returns to the previous place.
- Confirm and back lie on the usual buttons for the system. Show the symbols of the device in use, and change them when the player switches.
- On touch, controls lie under the thumbs with generous areas, and nothing important lies beneath the hands.
- Buying, deleting and overwriting saves ask first. Hold to confirm works well.

## Style

The interface belongs to the world of the game. Take materials, shapes and lettering from it, and choose one strong idea instead of generic panels with glowing edges. Decorative lettering suits titles only. For everything that has to be read, use a plain face that fits.

Movement in menus is short and can be interrupted. A beautiful opening animation is a nuisance the fortieth time.

## Accessibility

Subtitles with speaker names and adjustable size, remappable controls, options for colour vision, less screen shake and flashing, and difficulty that can be changed. Plan them early, because they're hard to add later. Avoid rapid flashing altogether.

## Check

- Take a screenshot of the busiest moment and list what stands out, in order. Is the most urgent thing first?
- View it in greyscale and at a third of the size.
- Hide each element of the HUD in turn. Which decision becomes impossible? If none, remove it or show it only when needed.
- Go through all menus with a controller only.
- Try the longest language and the largest numbers.
