---
name: explanatory-diagrams
description: Draw architecture, flow, sequence and process diagrams that a reader understands, in Mermaid or SVG. Use to explain a system, process or decision in a picture.
---

# Diagrams that explain something

## Which question?

| Question | Diagram |
|---|---|
| What parts are there, who talks to whom? | Boxes and arrows, one level of detail |
| What happens in what order between several parties? | Sequence |
| What decisions lead where? | Flow chart |
| What states can one thing have? | State diagram |
| How do data belong together? | Entity relationship |
| Who does what in a process? | Lanes (swimlanes) |
| When does what take place? | Time line, Gantt |
| How is something nested? | Tree or nested boxes |

One diagram answers one question. If "and also" comes up, make a second one. A simple list or table is better if there are no relations to show.

Write the title as a statement: "Payments are confirmed only by the webhook", not "Payment architecture".

## Get the content from the source

Read the code, configuration or text first, and list nodes and connections with the place where you found them. Don't draw in anything because "it's usually there", such as a cache or load balancer. Mark uncertain ones and ask. Then cut: 5 to 9 nodes, at most about 12. Everything that doesn't help with the title's statement goes out, or is combined ("3 workers").

## Mermaid or SVG?

**Mermaid** if it lives in Markdown, changes with the code, and an ordinary look is enough. GitHub, GitLab, Obsidian and VS Code render it. **SVG** if the position itself says something, for presentations and front pages, or when Mermaid tangles the lines.

### Mermaid

```mermaid
flowchart LR
  shop["Shop (Next.js)"] -->|"create payment"| api["Payment API"]
  api -->|"intent"| psp["Payment provider"]
  psp -.->|"webhook: paid"| api
  api --> db[("Orders")]
  subgraph ours["Our servers"]
    api
    db
  end
  classDef focus fill:#ffe9b8,stroke:#b26a00,color:#1b1f24;
  class api focus;
```

Traps:

- Put every label in quotes. Parentheses and square brackets in it are a syntax error otherwise.
- `end` in lower case as an id or unquoted label breaks flow charts. Ids beginning with `o` or `x` right after `---` become arrow heads: `A---oB`. Leave a space.
- Line break in a label: `<br/>`. Special characters: `#quot;`, `#35;`.
- A direction inside a `subgraph` is ignored when its nodes are linked to the outside.
- Set `color` along with `fill`, or text disappears in the dark theme.
- The order of the lines determines the position. Main path first. If lines cross, swap the order or switch from `LR` to `TB`.
- Sequence: `autonumber`, `alt`/`else`/`end` for branches, `-)` for asynchronous messages. Semicolons in the text end the line.
- Long chains of more than six nodes get too small in a column 700 px wide. Use `TB`, or divide them.

**Render to check.** Platforms run different versions, so new diagram types (`-beta`) may fail there. Mermaid 13 (December 2026) draws without a browser:

```powershell
npx -y mermaid@13 render diagram.mmd --format svg > diagram.svg
npx -y mermaid@13 render diagram.mmd --format ascii
```

With version 12 and older you need `npx -y -p @mermaid-js/mermaid-cli mmdc -i diagram.mmd -o diagram.svg`, which downloads a browser. In web pages since version 13 `startOnLoad` is off, so call `mermaid.run()`.

### SVG

1. Set a grid: box 180 × 64, distance 80 across and 48 down. Calculate all positions from column and row in a small script. Never estimate by eye.
2. Main path in one line from left to right or top to bottom. Side matters above or below it.
3. Lines only horizontal and vertical, with a bend radius of 8, ending in the middle of an edge. None through a box, none on top of another.
4. Arrow head as a marker:

```svg
<marker id="arrow" viewBox="0 0 10 10" refX="9" refY="5" markerWidth="7" markerHeight="7" orient="auto-start-reverse">
  <path d="M0 0 10 5 0 10z" fill="#59636e"/>
</marker>
```

Make one marker per line colour. `fill="context-stroke"` would take the line's colour by itself, but Safari and many programs draw it black.

5. Text 14 to 16 px at final size, at most three lines. Measure width before setting the box, or allow about 0.6 × size per character plus 32 px.
6. Labels on lines with the background colour behind them, near the start of the line.

## Meaning of the signs

- One shape per kind (service, store, person, external). At most four kinds. A legend only if they don't explain themselves.
- Solid for a call, dashed for asynchronous or optional. No more than two kinds of line.
- The arrow points in the direction in which the call or the data goes. Decide on one, and stick with it. Label it with a verb: "reads price", not "HTTPS".
- One accent colour for what the title is about. The rest is grey. Boundaries (network, team) as a quiet area.
- Same level: don't put "AWS" next to "function parsePrice()".
- Always name failure paths if they matter: "no answer after 5 s".

## Sequence and flow

Sequence: 3 to 5 parties, arranged so that messages run mostly to the right. Leave out trivial replies. Break off at 12 to 15 messages.

Flow: decisions as questions with labelled exits ("yes", "no, over 500 €"). The normal case goes straight on, exceptions branch off sideways. Every path has an end.

## Beside the diagram

One or two sentences with the statement, for people who can't see it as well. In Mermaid `accTitle:` and `accDescr:`. In SVG `<title>`. Note the date and the state of the code if it can become outdated. Keep the source (`.mmd` or the script) next to the picture.

## Check

1. Render and open the picture. At the width it appears in, not enlarged. Is the smallest text readable?
2. Follow every arrow aloud: "Shop *creates payment* at Payment API." Does each sentence match the code?
3. Describe in one sentence what the picture alone shows, without the text. If that isn't the title, rework it.
4. No crossings that could be avoided, no line through text, no lonely node.
5. Light and dark theme, and printed in grey.
6. Take away one node. If nothing's missing, leave it out.
