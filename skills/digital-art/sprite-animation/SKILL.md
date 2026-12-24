---
name: sprite-animation
description: Animate game characters and effects frame by frame - walk, run, jump, attack, idle, explosions - with timing and clean sheets. Use for sprite sheets or animation that looks stiff, floaty or jittery.
---

# Sprite animation

## Poses before frames

Every movement consists of a few telling poses. Draw those first, check them in motion, and only then add what's between them. A good attack has four: wind-up, strike, impact, recovery. If it doesn't work with four, twelve won't help.

Exaggerate the poses beyond what seems right in a still. At speed most of it is lost.

## Time makes the weight

| Impression | Means |
|---|---|
| Heavy | Long wind-up, quick fall, long recovery |
| Light | Short preparation, long hang in the air |
| Powerful | Very few frames in the strike itself, a short stop on impact |
| Nervous | Short, uneven pauses |
| Calm | Slow and even, tiny movement |

Give each frame its own duration instead of adding more frames. Holding a pose for a moment gives strength. In a game the response comes first: the player's action has to show within a frame or two, so a hero's wind-up is short, while an enemy's is long and readable.

## Typical cycles

- **Idle**: breathing, two to four frames, slow. Occasionally a blink or a glance, so that the loop doesn't show.
- **Walk**: contact, down, passing, up, and the same for the other leg. The head goes up and down gently. Arms swing against the legs.
- **Run**: leaning forward, with a moment when both feet are off the ground.
- **Jump**: crouch, stretch, peak, fall, landing with give. The program moves the figure, so the frames only show the pose.
- **Hit**: one bright frame and a recoil.
- **Explosion**: the brightest and largest frame comes almost at the beginning. Then it breaks up and fades slowly.

Loose parts such as hair, cloak, tail and ears follow a little later and swing on after the body has stopped. That's the cheapest way to bring a figure to life.

## Keeping it still where it should be

Jitter comes from volume that changes by accident. Compare each frame with the previous one, keep head and torso as fixed parts and move them in whole pixels. Mark a common point, usually between the feet, and place it identically in all frames. In a walk on the spot the standing foot moves back evenly, at the speed at which the figure travels. Otherwise it slides.

## Sheets

All cells are the same size, with room for the largest movement. Leave a gap between them so that neighbours don't shine through. One movement per row, named clearly. Write down the order, durations, the common point and whether it loops. Look up which layout the engine expects before drawing eighty frames.

Turning the figure by mirroring saves half the work. Check what then lies on the wrong side, such as weapon, writing or light.

## Check

- Play it at real speed and real size, in its game or on a similar background.
- Watch the loop twenty times. Where does it catch?
- Look only at the feet, then only at the head.
- Play it as a silhouette. Is the action clear?
- Switch between movements. Does it jump from run to idle?
