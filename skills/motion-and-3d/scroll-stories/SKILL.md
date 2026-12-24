---
name: scroll-stories
description: Design pages that tell a story while scrolling - fixed scenes, step-by-step graphics, chapters, reveals. Use for scrollytelling, product stories, long reads with visuals or annual reports.
---

# Stories told by scrolling

## Is there a story?

Scrolling as a means of telling suits things with a sequence or a change: a process, a journey, growth over time, a product from outside to inside. If the content is a list of advantages, a normal page is better.

Write the story as a series of steps first, each with one sentence and one picture. Five to nine steps are plenty. Read them aloud without pictures. If the thread is missing there, effects won't replace it.

## Patterns

| Pattern | Suits |
|---|---|
| Fixed picture, text passes beside or over it | Explaining a chart, map or object step by step |
| Chapters filling the screen | Mood, places, people |
| Object that turns or comes apart | Products, technology |
| Long picture that moves past | Timelines, depth, distance |
| Normal text with single moving pictures | Reports. Often the best choice |

Change between dense and quiet parts. After an elaborate scene comes ordinary text.

## Rules for the scene

- The scroll wheel belongs to the reader. Don't change its speed, don't trap it, don't jump. Every move is reversible by scrolling back.
- One change per step, and the text names it. Then the reader knows where to look.
- The change is finished when the text is in reading position, and stands still while it's read.
- Bind continuous things such as turning and zooming directly to the scroll position. Trigger short things such as appearing once.
- Every scene must hold for as long as reading takes. Too long a distance without a change feels broken.
- Text never lies over a moving, detailed area.

Reveal effects on every paragraph tire people and make the page seem slow. Use them for the few moments that matter.

## Phones

Less height, thumbs and moving browser bars. Place text over the lower part of the picture on a plate, not beside it. Simplify the scenes, or show them as a series of still pictures. Design this version first if most readers come from phones.

## Building it

The browser's own means go a long way: sticky positioning for fixed scenes, an observer for "which step is visible?", and scroll-linked animation where supported. Take a library only for truly complex sequences. Keep all states of a scene in one place as a list of steps. Then going back, jumping and reloading in the middle lead to the right state.

Load heavy pictures shortly before they're needed and reserve their space. Prefer drawn or calculated graphics over hundreds of single frames.

## For everybody

The entire content exists as ordinary text and pictures in the right order. It must work with reduced motion, by keyboard, with a screen reader, without a script and in print. Offer a table of contents for long stories. A reader looking for one figure should find it without going through the performance.

## Check

- Scroll very fast, very slowly, backwards, and jump to the end.
- Reload in the middle.
- Read only the texts of the steps. Is the story complete?
- Check at phone size with touch emulation. Address bars and momentum behave differently on real phones, so ask the user to try one.
- Write down what stays in mind after one pass. If it's an effect and not the message, simplify that scene.
