---
name: large-data-tables
description: Build tables with many rows or columns - sorting, filtering, sticky headers, selection, virtual scrolling, small screens. Use for admin lists, logs and data grids.
---

# Tables with a lot in them

## How many rows?

| Rows | Way |
|---|---|
| Up to about 200 | Plain table, everything in the browser |
| Up to about 5,000 | Load all, sort and filter in the browser, draw only the visible rows or 50 per page |
| More | Sort, filter and page on the server |

Pages or endless scrolling? **Pages** for anything people search, compare and return to: position can be linked, the end can be reached. **Virtual scrolling** for logs and grids that are skimmed. "Load more" for short lists. Endless scrolling with a footer below never works.

Before drawing, ask what the table is for: finding one entry, comparing, or acting on many. That decides which 5 to 7 columns are visible at first. The rest goes into a detail view or a column menu.

## Markup

Use `<table>`, with `<caption>`, `<th scope="col">`, and `<th scope="row">` for the name of the row. Don't build it from `div`s unless you use virtual scrolling with a library that sets the roles.

```css
.wrap { overflow: auto; max-height: 70dvh; }
table { border-collapse: separate; border-spacing: 0; min-width: 100%; }
th, td { padding: .5rem .75rem; text-align: start; vertical-align: top; border-bottom: 1px solid var(--line); }
thead th { position: sticky; top: 0; z-index: 2; background: var(--surface); }
tbody th { position: sticky; left: 0; z-index: 1; background: var(--surface); }
thead th:first-child { left: 0; z-index: 3; }
.num { text-align: end; font-variant-numeric: tabular-nums; }
```

- `border-collapse: collapse` lets the lines of sticky cells scroll away. That's why it's `separate`.
- Sticky cells need an opaque background.
- The scroll area gets `tabindex="0"`, `role="region"` and an `aria-label`, so that it can be scrolled by keyboard.
- Numbers aligned at the end with the same number of decimals, and the unit in the header. Text aligned at the start. Header aligned like its column. Nothing centred except ticks.
- Empty cells: a dash for "doesn't apply". Zero is `0`. Show missing data differently.
- Cut long text in one line with `max-width` and `text-overflow`, and make the full text reachable, not only through `title`.
- Dates in one format of fixed width, `2026-05-01` or `1 May 2026`. "3 hours ago" can't be compared or sorted by eye.
- Thin lines or some space are enough. Stripes only for wide tables with many columns.

## Sorting

- A `<button>` in the header, with `aria-sort="ascending"` on the active `<th>` only.
- First click in the useful direction: names A to Z, numbers and dates from the top.
- Always a second criterion with a unique value, or rows jump between pages: `ORDER BY status, id`.
- Compare text with `new Intl.Collator(lang, { numeric: true })`, created once. Then `Item 2` comes before `Item 10`.
- Empty values at the end, in both directions.
- If only one page is loaded, don't sort in the browser. That sorts 50 of 10,000 rows, and looks right.

## Filtering and searching

- Active filters are visible as removable labels, with "Clear all" and the number of results: "38 of 12,400".
- Filters, sorting and page live in the URL. A new filter goes back to page 1.
- Search after a pause of 200 to 300 ms, and discard late answers of older requests.
- Keep old rows dimmed while new ones load. Don't clear the table, since it jumps.
- No results: say which filter causes it, and offer to clear it.

On the server never pass column names from the request into SQL. Look them up in a list. Pages far back get slow with `OFFSET`. Use the last value as a starting point (`WHERE (created_at, id) < ($1, $2)`). Exact counts over millions of rows are expensive, so show "more than 10,000".

## Selecting and acting

- A checkbox per row, with a label that names it (`aria-label="Select invoice 1042"`), and one in the header with the state `indeterminate`.
- "Select all" is ambiguous. After ticking the page say: "50 on this page selected. Select all 12,400?"
- Selection survives sorting and paging, and is stored by id, not by position.
- Shift+click for ranges.
- The action bar appears with the number and doesn't move the table. Report the result: "47 archived, 3 failed", with the reasons.
- If the whole row opens a detail, make the name a real link. A click on the row is an addition, and mustn't fire when someone selects text or hits a checkbox.

## Virtual scrolling

Only when more than about 1,000 rows must be in one scroll area. It costs: search in the page, printing, copying and screen readers see only what's drawn. Use a library: `@tanstack/react-virtual` (also for Svelte, Vue and others), AG Grid or similar for whole grids.

- Fixed row height, if at all possible. Otherwise `measureElement`, with a good estimate, or the scroll bar jumps.
- `getItemKey` returns the id, not the index.
- `overscan` of 5 to 10 rows.
- Fixed column widths: with rows of their own, widths would jump while scrolling. `table-layout: fixed` with `<colgroup>`, or grid with one template for all.
- `aria-rowcount` on the table and `aria-rowindex` on the rows.
- Browsers limit an element's height to about 17 to 33 million pixels. Above some 500,000 rows of 35 px you need paging or a scaled scroll bar.
- Focus is lost when the focused row leaves the picture. Keep it drawn.

For editable grids follow the ARIA pattern `grid`: one tab stop, arrow keys inside, Enter to edit, Esc to cancel. That's a lot of work, so use a library.

## Small screens

Decide by purpose. **Comparing:** keep the table, scroll sideways, first column fixed, with a visible edge or shadow showing there's more. **Finding one entry:** a list with the two or three most important values per row, the rest behind it. Turning each row into a card with all twelve fields makes everything endless.

If you change `display` on table elements, they lose their meaning for screen readers. Add the roles, or draw a separate list.

## Live data

Rows mustn't jump under the mouse. Collect new ones and show "12 new" on top. Mark changed values briefly. Pause while someone selects or scrolls. Update at most about once a second.

## Check

- With 0, 1, 50 and 10,000 rows, a very long name, and all optional fields empty.
- Sort by each column and compare with a direct query of the data.
- Reload with filter and page in the URL: the same view.
- Scroll in both directions: header and first column stay, no gaps, no text shining through.
- Keyboard: sort, select, open, scroll sideways.
- In the Performance panel scroll quickly: no long tasks, no empty areas for longer than a moment.
- Print, or export as CSV: complete, with the active filter.
