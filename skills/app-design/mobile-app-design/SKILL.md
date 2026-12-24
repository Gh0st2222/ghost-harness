---
name: mobile-app-design
description: Design screens and navigation for phone and tablet apps on iOS and Android. Use for a new mobile app, a screen that feels cramped, tab bars, gestures or adapting one design to both systems.
---

# Designing mobile apps

## Start with the situation

A phone is used with one hand, in short moments, often with a poor connection and something else going on. Write down the one thing people open the app for, and count the taps to it from a cold start. Everything else may be further away.

One screen has one job. If a screen needs two headlines, it's two screens.

## Navigation

| Structure | Pattern |
|---|---|
| Three to five equal areas, switched often | Tab bar at the bottom, always visible |
| One main area with details | List that leads into detail screens |
| A task with steps | Full-screen flow with progress and a clear way out |
| A short side task | Sheet from the bottom |
| Rare things: profile, settings | Behind an icon at the top |

Don't hide main areas in a side menu. Each tab remembers where the user was in it. "Back" always leads one step back, never somewhere surprising, and Android's back gesture must work on every screen, closing sheets and keyboards first.

## Reach and touch

- The main action lies in the lower half, where the thumb is. Destructive ones don't lie next to it.
- Targets of about a fingertip, with space between them. The visible icon may be smaller than the area that reacts.
- Every gesture has a visible alternative. Swiping to delete is a shortcut, not the only way.
- Keep content clear of the camera cutout, rounded corners and the system's gesture area, while backgrounds run to the edge.
- When the keyboard opens, the active field and the button to continue stay visible.

## iOS and Android

Follow each system's habits for navigation, dialogs, switches, date pickers, sharing and text sizes, because people bring them from their other apps. The brand shows in colour, type, imagery, wording and one or two components of its own. Check the current Apple and Material guidelines for measurements, as they change with system versions.

Support the user's text size. Layouts have to survive large text by growing or wrapping, not by cutting off.

## Larger screens

A tablet isn't a stretched phone. Show list and detail side by side, move the tabs to the side, and limit the width of text. Apps now also appear in resizable windows and on foldables, so design for widths and not for devices.

## Waiting and being offline

Show the last known content at once and refresh it quietly. Actions take effect immediately and are sent when a connection exists. Ask for permissions when the user taps the thing that needs them, with the reason beforehand, and keep the app usable after a no.

## Check

- Mark every tap of the main task on the screens. Are they large enough, and within reach of a thumb at the bottom?
- View it on the smallest supported phone with large text and the longest language.
- Go back from every screen.
- Turn off the network in the middle of a task.
- Leave the app during a form and return. Is everything still there?
- View screenshots at real size, since a monitor makes everything seem larger. Holding it, reaching and walking need a real phone, so name that as untested if you had none.
