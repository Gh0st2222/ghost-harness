---
name: web-charts
description: Choose and build charts for the web that read correctly - scales, labels, colour, tooltips, live data. Use for graphs in dashboards or reports, with SVG, canvas or a library.
---

# Charts on the web

## What should it say?

Write the sentence the reader should take away: "Returns doubled in March, only in shoes." That becomes the title and decides the form. If you can't write a sentence, you need a table, or a tool for exploring, not a chart.

| Statement | Form |
|---|---|
| One number | The number, large, with comparison: "4,120, 12% above April" |
| Development over time | Line. Bars if there are few periods or amounts per period |
| Comparing categories | Horizontal bars, sorted by value |
| Shares of a whole | One stacked bar, or bars. A pie only for 2 to 3 parts |
| Shares over time | Stacked areas, up to 4 parts. The important one at the bottom |
| Before and after | Two points with a line per category (slope or dumbbell) |
| Distribution | Histogram, or box plots for comparing groups |
| Relation of two values | Scatter plot, with transparency for many points |
| Two categories by value | Heat map with numbers in it |
| Two units | Two charts one above the other, with the same time axis. No second y-axis |

For 2 to 5 values a sentence or a small table is often better.

## Honest scales

- Bars and areas begin at zero, always. Lines needn't, but then mark the range.
- The time axis is proportional. Missing months leave a gap. The line isn't drawn through as if there were data.
- Mark the running, incomplete period as such (dashed), or it looks like a fall.
- Logarithmic only for growth over orders of magnitude, with a label.
- Round values on the axis, 3 to 6 ticks, unit once.
- Per person or in percent, when groups differ in size. Say how many cases there are.
- Several small charts share the same scale, or say that they don't.

## Drawing

- **Label directly:** the name at the end of the line, the value at the bar. A legend only when that's impossible, in the order of the lines.
- **Colour means something.** Grey for everything, one strong colour for what the title is about. Up to 5 or 6 distinguishable categories, the rest as "other". Ordered values get one hue from light to dark, deviations from a middle two hues.
- Colour never alone, since about 8% of men see red and green badly. Add labels, dashes or shapes. Lines and bars need 3:1 against the background.
- The same thing has the same colour in all charts, also when a filter removes others.
- Faint grid lines, only in the direction you read. No frame, shadow, 3D or gradient.
- Bars at about 60 to 80% of the step. Rounded corners only at the end, not at the base.
- Long names: horizontal bars, never slanted text.
- Number format from `Intl.NumberFormat(lang, { notation: "compact" })`, and dates from `Intl.DateTimeFormat`.

## Technique

| | When |
|---|---|
| Own SVG with `d3-scale` and `d3-shape` | One or two charts with an exact look |
| Observable Plot | Quick analysis, many standard forms |
| Recharts, LayerChart, Chart.js | Usual dashboards in the framework |
| ECharts | Many types, zoom, large data |
| uPlot, canvas | Time series with 10,000 points and more |

Take what the project has. SVG up to about 2,000 elements, then canvas. More points than pixels are useless, so summarise first: minimum and maximum per pixel column, or LTTB. An average would hide peaks.

```tsx
const x = scaleUtc([data[0].date, data.at(-1).date], [m.left, w - m.right]);
const y = scaleLinear([0, max(data, d => d.value)], [h - m.bottom, m.top]).nice();
const path = line<Row>().defined(d => d.value != null).x(d => x(d.date)).y(d => y(d.value));
```

- `defined` creates the gaps.
- Size: measure the container with `ResizeObserver` and draw in real pixels. Scaling a `viewBox` makes the text tiny on phones.
- Leave room for the longest label, by measuring rather than guessing.
- On phones: fewer ticks, labels above the bars, height at least 220 px. Don't just shrink.
- Read colours from CSS variables, so that the dark theme works. With canvas use `getComputedStyle`, and draw again on a change.
- Canvas: size times `devicePixelRatio`.
- Dates as `2026-05-01` are midnight UTC in JavaScript. With `scaleTime` the day shifts in America. Use UTC scales and UTC formats for whole days.
- A chart inside a tab that's hidden has width 0. Draw when it's shown.

## Tooltips and interaction

Everything important is visible without a tooltip. It adds exact values.

- For lines: a vertical guide at the nearest date, with all series in one box. The target is the whole area, not the 3-pixel point.
- Touch: tap instead of hover. Keyboard: the chart can be focused, arrow keys go from point to point.
- The box stays inside the picture and doesn't cover the point.
- Zoom and pan only for data worth exploring, with "Reset".

## Live values

Fixed scale, or one that changes in steps. An axis jumping every second can't be read. Update at most once a second, with a sliding time window. Pause on hover. Show the age: "as of 14:02:10", and clearly when the connection is broken. No animation of values that change all the time.

## For everyone

- `role="img"` with an `aria-label` containing the statement: "Returns by month: from 210 in January to 430 in March". Not each point as an element of its own.
- The data as a table underneath, folded in `<details>`, or a CSV download.
- Source and time range in a line below.

## Check

1. Compare three values in the picture with the data, among them the largest and one date at the edge.
2. Show it to someone for five seconds, or look away and back: what remains? Is it the title's sentence?
3. With no data, one point, all values equal, negative ones, a peak a hundred times larger, and 30 categories.
4. In grey scale, and with DevTools' simulation of colour blindness.
5. At 360 pixels and in the dark theme: no overlapping labels.
6. Remove elements one at a time. What nobody misses stays out.
