"""Looks for typical faults in a .pptx file. Needs: pip install python-pptx pillow

  python check-deck.py deck.pptx [--font C:/Windows/Fonts/segoeui.ttf]

Text heights are estimates from the given font, so treat "may overflow" as a hint to look.
"""
import argparse, re, sys
from PIL import ImageFont
from pptx import Presentation
from pptx.util import Pt


def shapes(items):
    for s in items:
        if s.shape_type == 6:  # group
            yield from shapes(s.shapes)
        else:
            yield s


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("deck")
    ap.add_argument("--font", default="C:/Windows/Fonts/segoeui.ttf")
    ap.add_argument("--min", type=float, default=14, help="smallest allowed text in points")
    a = ap.parse_args()
    prs, found = Presentation(a.deck), []
    W, H = prs.slide_width, prs.slide_height
    ruler = ImageFont.truetype(a.font, 100)
    titles = {}
    for n, slide in enumerate(prs.slides, 1):
        def bad(msg):
            found.append(f"slide {n}: {msg}")
        title = slide.shapes.title
        text = title.text_frame.text.strip() if title is not None else ""
        if not text:
            bad("no title placeholder filled (outline view and screen readers need it)")
        elif text in titles:
            bad(f"same title as slide {titles[text]}")
        titles.setdefault(text, n)
        boxes, words = [], 0
        for s in shapes(slide.shapes):
            if None in (s.left, s.top, s.width, s.height):
                continue
            if s.left < -9525 or s.top < -9525 or s.left + s.width > W + 9525 or s.top + s.height > H + 9525:
                bad(f"'{s.name}' runs off the slide")
            if s.is_placeholder and s.has_text_frame and not s.text_frame.text.strip():
                bad(f"empty placeholder '{s.name}'")
            if s.shape_type == 13:
                alt = s._element.nvPicPr.cNvPr.get("descr") or ""
                if not alt or re.search(r"\.\w{3,4}$", alt):
                    bad(f"picture '{s.name}' has no real alternative text: {alt!r}")
            if not s.has_text_frame or not s.text_frame.text.strip():
                continue
            tf, height = s.text_frame, 0
            words += len(tf.text.split())
            room = s.width - (tf.margin_left or 0) - (tf.margin_right or 0)
            for p in tf.paragraphs:
                sizes = [r.font.size.pt for r in p.runs if r.font.size] or ([p.font.size.pt] if p.font.size else [])
                size = max(sizes, default=None)
                if size is None:
                    height = None
                    break
                if min(sizes) < a.min:
                    bad(f"'{s.name}' has text of {min(sizes):g} pt")
                lines, line = 1, 0
                for word in p.text.split(" "):
                    w = Pt(ruler.getlength(word + " ") * size / 100)
                    if line and line + w > room:
                        lines, line = lines + 1, 0
                    line += w
                spacing = p.line_spacing if isinstance(p.line_spacing, float) else 1.0
                height += Pt(size * 1.2 * spacing) * lines + (p.space_after or 0) + (p.space_before or 0)
            if height and height > s.height - (tf.margin_top or 0) - (tf.margin_bottom or 0) + Pt(3):
                bad(f"'{s.name}' text may overflow: about {height / 12700:.0f} pt in {s.height / 12700:.0f} pt: {tf.text[:40]!r}")
            boxes.append((s.name, s.left, s.top, s.left + s.width, s.top + s.height))
        for i, (n1, l1, t1, r1, b1) in enumerate(boxes):
            for n2, l2, t2, r2, b2 in boxes[i + 1:]:
                if min(r1, r2) - max(l1, l2) > 12700 * 4 and min(b1, b2) - max(t1, t2) > 12700 * 4:
                    bad(f"'{n1}' and '{n2}' overlap")
        if words > 70:
            bad(f"{words} words")
    print(f"{len(prs.slides)} slides, {W / 914400:.2f} x {H / 914400:.2f} in")
    print("titles read in order:")
    for t, n in titles.items():
        print(f"  {n:>2}  {t or '-'}")
    print("\n".join("! " + f for f in found))
    print("problems:", len(found))
    sys.exit(1 if found else 0)


main()
