---
name: slide-decks
description: Plan and build presentations as editable PowerPoint files with python-pptx, one point per slide. Use for decks, pitches, talks and .pptx templates.
---

# PowerPoint files that people can edit

## Story before slides

Clarify: who's in the audience, what should they decide or know afterwards, how many minutes, is it presented or read? A deck to be read may have more text. One to be presented may not. Count on one to two minutes per slide.

Write only the titles first, as complete statements:

1. Half of all support requests are about invoices
2. Three questions account for 80% of them
3. A page for invoices would answer all three
4. It costs four weeks and pays off by autumn
5. We need a decision by 14 May

If the titles read in order tell the story, build the slides. "Overview", "Background" and "Results" are not titles. Show this list to the user before building for more than about ten slides.

One statement per slide, and one proof for it: a number, chart, picture, comparison, or at most three to four short points. Take away whatever doesn't prove the title. Figures and quotes only from the user's material, with the source in small type below.

## Template or new?

With a template from the user (`Presentation("template.pptx")`): list layouts and placeholders, and fill them. Don't place free text boxes over them.

```python
for i, l in enumerate(prs.slide_layouts):
    print(i, l.name, [(p.placeholder_format.idx, p.placeholder_format.type, p.name) for p in l.placeholders])
```

Without one: python-pptx's default is 4:3 and looks like 2007. Set 16:9 and your own master values. After changing the size the layouts' placeholders keep their 4:3 position, so set them in the layout once, not on every slide.

```python
from pptx import Presentation
from pptx.util import Inches, Pt, Emu
from pptx.dml.color import RGBColor
from pptx.enum.text import MSO_ANCHOR, PP_ALIGN
from pptx.chart.data import CategoryChartData
from pptx.enum.chart import XL_CHART_TYPE, XL_LABEL_POSITION

INK, GREY, ACCENT = RGBColor(0x1B, 0x1F, 0x24), RGBColor(0x8A, 0x93, 0x9E), RGBColor(0xC8, 0x4B, 0x1F)
prs = Presentation(); prs.slide_width, prs.slide_height = Inches(13.333), Inches(7.5)
layout = next(l for l in prs.slide_layouts if l.name == "Title Only")
t = layout.placeholders[0]; t.left, t.top, t.width, t.height = Inches(.8), Inches(.6), Inches(11.7), Inches(1.2)
for p in list(layout.placeholders)[1:]: p._element.getparent().remove(p._element)   # date, footer, number

def slide(title, notes=""):
    s = prs.slides.add_slide(layout); tf = s.shapes.title.text_frame; tf.text = title
    tf.word_wrap, tf.vertical_anchor = True, MSO_ANCHOR.TOP
    p = tf.paragraphs[0]; p.alignment = PP_ALIGN.LEFT; f = p.runs[0].font
    f.size, f.bold, f.name, f.color.rgb = Pt(32), True, "Segoe UI", INK
    if notes: s.notes_slide.notes_text_frame.text = notes
    return s

def text(s, x, y, w, h, body, size=20, color=INK, bold=False):
    tf = s.shapes.add_textbox(Inches(x), Inches(y), Inches(w), Inches(h)).text_frame; tf.word_wrap = True
    for i, line in enumerate(body if isinstance(body, list) else [body]):
        p = tf.paragraphs[0] if i == 0 else tf.add_paragraph(); r = p.add_run(); r.text = line
        r.font.size, r.font.bold, r.font.name, r.font.color.rgb = Pt(size), bold, "Segoe UI", color
        p.space_after = Pt(size * .5)

s = slide("Three questions account for 80% of invoice requests", "Pause here. Ask who has seen this.")
cd = CategoryChartData(); cd.categories = ["Other", "Wrong address", "Second copy", "Due date"]; cd.add_series("Share", (.20, .19, .25, .36))
c = s.shapes.add_chart(XL_CHART_TYPE.BAR_CLUSTERED, Inches(.8), Inches(2), Inches(8), Inches(4.4), cd).chart
c.has_legend = c.has_title = False; c.value_axis.visible = False; c.value_axis.has_major_gridlines = False
c.category_axis.tick_labels.font.size = Pt(18); c.category_axis.format.line.fill.background()
pl = c.plots[0]; pl.gap_width = 45; pl.has_data_labels = True; d = pl.data_labels
d.number_format, d.number_format_is_linked, d.position = "0%", False, XL_LABEL_POSITION.OUTSIDE_END; d.font.size = Pt(18)
for i in range(4):
    f = pl.series[0].points[i].format.fill; f.solid(); f.fore_color.rgb = ACCENT if i else GREY
text(s, 9.4, 2.1, 3.2, 3, ["1,240 requests", "January to March"], 22)
text(s, .8, 6.75, 11.7, .4, "Source: support system, 1 April 2026", 14, GREY)
prs.save("deck.pptx")
```

- Charts as real charts, so that the user can change the data. Tables as real tables. Bars are drawn from bottom to top, so sort in reverse.
- Title always in the title placeholder. Outline, navigation and screen readers depend on it.
- Pictures: `add_picture` with only `width` *or* `height`, or they're distorted. For a fixed frame crop with `crop_left` and so on. Alternative text: `pic._element.nvPicPr.cNvPr.set("descr", "...")`. Otherwise the file name stands there. SVG isn't accepted, so use PNG at twice the size.
- `tf.text = ...` deletes the formatting of the placeholder's runs. In an existing file change `run.text`.
- python-pptx can't delete or copy slides officially, and can't do animations. Transitions are seldom a loss.
- `MSO_AUTO_SIZE.TEXT_TO_FIT_SHAPE` only takes effect when someone edits the text in PowerPoint. Calculate sizes yourself.

## Layout

- Margins of 0.8 inch, everything on a grid of 12 columns. Title in the same place on every slide.
- Title 28 to 36 pt, at most two lines. Text 18 to 24 pt, never less than 14 except the source.
- One or two typefaces that the recipient has: Segoe UI, Calibri, Arial, Georgia. Others get replaced without a warning, and lines break differently.
- One accent colour for the proof. The rest grey.
- Vary by content: large number, chart with a sentence, comparison in two columns, picture over the full area, quotation. Not the same title with five bullets each time.
- No line below the title, no icons beside every point, no logo larger than small on every slide.
- Dark background only for a dark room. Projectors swallow light grey.
- What's said goes into the notes, not on the slide.

At the end stands the decision or next step with a name and a date, not "Thank you" or "Questions?". Details that may be asked for come after it as an appendix.

## Check

1. `python scripts/check-deck.py deck.pptx` in this folder finds overflowing text, overlaps, small type, empty placeholders, missing titles and alternative texts. It also prints the titles in order.
2. **Look at the slides as pictures.** With PowerPoint: export through COM (`$p.SaveAs("C:\out", 18)` gives PNG). With LibreOffice: `soffice --headless --convert-to pdf deck.pptx`. If neither is installed, say that nobody has seen the slides rendered yet, and leave more room in all boxes.
3. All slides as a contact sheet: is the rhythm varied, is the style the same?
4. Compare each number with the source.
5. Click in the file: can title, chart data and table be edited?
6. Read the titles aloud with a stopwatch, a minute per slide. Too long? Move slides to the appendix.
