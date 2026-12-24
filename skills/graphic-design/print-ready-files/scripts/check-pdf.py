"""Checks a PDF before it goes to a printer. Needs: pip install pikepdf

  python check-pdf.py file.pdf [--bleed 3] [--dpi 300]
"""
import argparse, sys
import pikepdf
from pikepdf import Name

MM = 72 / 25.4


def mul(m, n):
    a, b, c, d, e, f = m
    A, B, C, D, E, F = n
    return (a*A+b*C, a*B+b*D, c*A+d*C, c*B+d*D, e*A+f*C+E, e*B+f*D+F)


def mm(box):
    return f"{float(box[2]-box[0])/MM:.1f} x {float(box[3]-box[1])/MM:.1f} mm"


def space_name(cs):
    if cs is None:
        return "none"
    if isinstance(cs, Name):
        return str(cs)[1:]
    kind = str(cs[0])[1:]
    if kind == "ICCBased":
        return {1: "ICC gray", 3: "ICC RGB", 4: "ICC CMYK"}.get(int(cs[1].N), "ICC")
    if kind == "Indexed":
        return "Indexed " + space_name(cs[1])
    if kind == "Separation":
        return "Spot " + str(cs[1])[1:]
    return kind


class Report:
    def __init__(self):
        self.fonts, self.images, self.spaces, self.ink, self.flags = {}, [], set(), 0, set()


def walk(content, res, ctm, rep, seen):
    stack = []
    fonts = res.get("/Font", {})
    for f in fonts.values():
        d = f.DescendantFonts[0] if "/DescendantFonts" in f else f
        fd = d.get("/FontDescriptor")
        embedded = f.get("/Subtype") == Name.Type3 or (fd is not None and any(k in fd for k in ("/FontFile", "/FontFile2", "/FontFile3")))
        rep.fonts[str(f.get("/BaseFont", "/Type3"))[1:]] = embedded
    for gs in res.get("/ExtGState", {}).values():
        if float(gs.get("/ca", 1)) < 1 or float(gs.get("/CA", 1)) < 1 or isinstance(gs.get("/SMask"), pikepdf.Dictionary):
            rep.flags.add("transparency")
    for ops, op in pikepdf.parse_content_stream(content):
        op = str(op)
        if op == "q":
            stack.append(ctm)
        elif op == "Q" and stack:
            ctm = stack.pop()
        elif op == "cm":
            ctm = mul([float(x) for x in ops], ctm)
        elif op in ("rg", "RG"):
            rep.spaces.add("DeviceRGB")
        elif op in ("g", "G"):
            rep.spaces.add("DeviceGray")
        elif op in ("k", "K"):
            rep.spaces.add("DeviceCMYK")
            rep.ink = max(rep.ink, sum(float(x) for x in ops) * 100)
        elif op in ("cs", "CS"):
            n = str(ops[0])
            rep.spaces.add(space_name(res.get("/ColorSpace", {}).get(n, ops[0])))
        elif op == "Do":
            x = res.get("/XObject", {}).get(str(ops[0]))
            if x is None:
                continue
            if x.Subtype == Name.Image:
                w = (ctm[0]**2 + ctm[1]**2) ** .5 / 72
                h = (ctm[2]**2 + ctm[3]**2) ** .5 / 72
                dpi = min(int(x.Width) / w, int(x.Height) / h) if w and h else 0
                rep.images.append((str(ops[0]), int(x.Width), int(x.Height), dpi, space_name(x.get("/ColorSpace")), bool(x.get("/ImageMask", False))))
                if "/SMask" in x:
                    rep.flags.add("transparency")
            elif x.Subtype == Name.Form and x.objgen not in seen:
                m = [float(v) for v in x.get("/Matrix", [1, 0, 0, 1, 0, 0])]
                walk(x, x.get("/Resources", res), mul(m, ctm), rep, seen | {x.objgen})


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("pdf")
    ap.add_argument("--bleed", type=float, default=3)
    ap.add_argument("--dpi", type=float, default=300)
    a = ap.parse_args()
    bad = []
    with pikepdf.open(a.pdf) as pdf:
        intents = pdf.Root.get("/OutputIntents", [])
        print(f"PDF {pdf.pdf_version}, {len(pdf.pages)} pages, output intent:",
              ", ".join(str(i.get("/OutputConditionIdentifier", "?")) for i in intents) or "none")
        for n, page in enumerate(pdf.pages, 1):
            r = Report()
            walk(page.obj, page.obj.get("/Resources", pikepdf.Dictionary()) if "/Resources" in page.obj else page.resources, (1, 0, 0, 1, 0, 0), r, set())
            trim, bleed = page.trimbox, page.obj.get("/BleedBox")
            print(f"\nPage {n}: media {mm(page.mediabox)}, trim {mm(trim)}, bleed {mm(bleed) if bleed is not None else 'not set'}")
            outer = bleed if bleed is not None else page.mediabox
            edges = [float(trim[0]-outer[0]), float(trim[1]-outer[1]), float(outer[2]-trim[2]), float(outer[3]-trim[3])]
            if min(edges) / MM < a.bleed - .05:
                bad.append(f"page {n}: bleed {min(edges)/MM:.1f} mm, wanted {a.bleed}")
            print("  colour spaces:", ", ".join(sorted(r.spaces | {i[4] for i in r.images if not i[5]})) or "none")
            if r.ink:
                print(f"  most ink in areas and text: {r.ink:.0f}%")
            for name, ok in sorted(r.fonts.items()):
                print(f"  font {name}: {'embedded' if ok else 'NOT EMBEDDED'}")
                if not ok:
                    bad.append(f"page {n}: font {name} not embedded")
            for name, w, h, dpi, cs, mask in r.images:
                print(f"  image {name}: {w} x {h}, {dpi:.0f} dpi, {'mask' if mask else cs}")
                if dpi < a.dpi * .75:
                    bad.append(f"page {n}: image {name} has only {dpi:.0f} dpi")
            if any("RGB" in s for s in r.spaces | {i[4] for i in r.images}):
                bad.append(f"page {n}: contains RGB")
            if r.ink > 300:
                bad.append(f"page {n}: {r.ink:.0f}% ink")
            if r.flags:
                print("  uses:", ", ".join(sorted(r.flags)))
    print("\n" + ("\n".join("! " + b for b in bad) if bad else "nothing found"))
    sys.exit(1 if bad else 0)


main()
