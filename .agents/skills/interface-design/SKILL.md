---
name: interface-design
description: Design and build interfaces that look considered and work properly - websites, landing pages, dashboards, app screens, components, themes and native desktop windows. Use when creating or restyling anything a person sees and interacts with.
---

# Interface design

## Decide the direction first

If the project already has a look, that is the direction. Read its theme file, tokens and two or three existing screens, then build with the same colors, spacing, radii and components. A new screen should look as if it was always there.

If you're starting fresh, take a minute before writing any markup:

1. Name the subject, who uses it, and the one job the screen has to do.
2. Write a sentence for the feel that would only fit this subject. "Clean and modern" fits everything, so it decides nothing. "A departures board for a night-train company" already suggests type, color and layout.
3. From that sentence choose: a background and text color, one accent, one or two typefaces, a spacing unit, a corner radius, and how depth is shown (borders, shadows or flat tone).
4. Pick one thing for the design to be remembered by, and keep everything around it quiet.

Without that step, the result drifts to the same page every time: purple-blue gradients, a centered hero with a pill label above it, three identical rounded cards with icons, emoji as icons, gradient text, glass panels, a colored stripe down the side of every card, cream backgrounds with a serif and terracotta. Any of these can be right when the brief asks for it. If one turns up by default, choose again. The second default is also a default: near-black with a neon accent is no more of a decision than purple gradients are.

Follow what the user specifies exactly, including when they ask for one of the looks above.

## Build it

**Layout.** Give the most important thing the most size, contrast or space, and let the rest step down. Group with spacing before reaching for boxes: more space between groups than within them. Use one spacing scale (4, 8, 12, 16, 24, 32, 48, 64) and `gap` instead of scattered margins. Let the content set the layout, since three features of unequal weight shouldn't be three equal cards.

**Type.** Set body text at 16px or close, line height about 1.5, and lines of 45 to 75 characters. Keep a scale with clear jumps, because sizes that are nearly equal look like mistakes. Large headings want tighter line height, around 1.1. Use tabular figures where numbers line up in columns.

**Color.** Define named roles such as background, surface, text, muted text, border, accent and danger, and use only those in components. Spend the accent on what matters most on the screen. Body text needs a contrast of 4.5:1 against its background; large text and control outlines need 3:1. Calculate it for muted text and for text on the accent, which are the usual failures.

**Dark themes.** Pick the colors separately instead of inverting. Lighter surfaces sit closer to the viewer, and saturated accents usually need toning down.

**Content.** Write real copy for the subject. Label buttons with what they do ("Save changes", not "Submit"). Don't invent testimonials, customer logos or statistics; mark placeholders plainly.

**Icons and images.** Use one icon set with one stroke weight. Use real assets if there are any, and don't draw a complex illustration in improvised SVG when type, color or layout could carry the page.

**Motion.** Use it to show what changed or where something went, at about 150 to 250 ms. Respect `prefers-reduced-motion`. Content must be visible even if a scroll animation never fires.

## Make it work

Build the states that exist in real use, not only the ideal one: hover, focus, active, disabled, loading, empty, error, and very long or missing text. Anything that looks clickable has to do something.

- Use real buttons, links, labels and inputs, so keyboard and screen reader support come with them. Keep a visible focus ring.
- Make touch targets about 44px on touch screens.
- Let the layout hold from 360px wide to a large monitor without sideways scrolling. Wide tables and code scroll inside their own container.
- For native windows, scale every measurement by the monitor's DPI, use the system's metrics and theme settings, and check resizing, maximizing and moving to another monitor.

## Look at it, then fix it

Render the real thing and open the screenshot. For a web page, view it around 390px and 1440px wide, and in both themes if there are two. Scroll the whole page, and try the main interactions.

Look first as a stranger would: where does the eye land, and is that the right place? Then check for overlaps, clipped text, uneven edges, inconsistent gaps, weak contrast, and lonely words at the end of headings. Fix what you find and look again. The first render nearly always has something wrong, so plan for at least two rounds.

Finish by removing something. If a border, label or effect can go without loss, take it out.

When the user wants to compare, show the old and new versions at the same size with the same content, from real builds.
