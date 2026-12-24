"""Colour ramps in OKLCH with contrast values. Standard library only.

  python ramp.py "#0b62d6"                     ramp of 11 steps from one colour
  python ramp.py "#0b62d6" --name blue --css   the same as CSS variables
  python ramp.py --contrast "#59636e" "#fff"   contrast of a pair (WCAG 2)
  python ramp.py --cvd "#d33" "#3a3" "#36c"    how far apart colours stay with colour blindness
"""
import argparse, itertools, math

STEPS = [50, 100, 200, 300, 400, 500, 600, 700, 800, 900, 950]
LIGHT = [.975, .945, .89, .82, .73, .64, .55, .47, .39, .31, .23]
CHROMA = [.12, .25, .45, .68, .9, 1, 1, .92, .78, .6, .45]


def parse(text):
    h = text.lstrip("#")
    h = "".join(c * 2 for c in h) if len(h) == 3 else h
    if len(h) != 6:
        raise SystemExit(f"not a colour: {text}")
    return [int(h[i:i + 2], 16) / 255 for i in (0, 2, 4)]


def to_hex(rgb):
    return "#" + "".join(f"{round(min(1, max(0, c)) * 255):02x}" for c in rgb)


def linear(c):
    return c / 12.92 if c <= .04045 else ((c + .055) / 1.055) ** 2.4


def gamma(c):
    return 12.92 * c if c <= .0031308 else 1.055 * c ** (1 / 2.4) - .055


def oklab(rgb):
    r, g, b = map(linear, rgb)
    l = math.cbrt(.4122214708 * r + .5363325363 * g + .0514459929 * b)
    m = math.cbrt(.2119034982 * r + .6806995451 * g + .1073969566 * b)
    s = math.cbrt(.0883024619 * r + .2817188376 * g + .6299787005 * b)
    return (.2104542553 * l + .793617785 * m - .0040720468 * s,
            1.9779984951 * l - 2.428592205 * m + .4505937099 * s,
            .0259040371 * l + .7827717662 * m - .808675766 * s)


def from_oklch(L, C, H):
    """sRGB for an OKLCH colour, with chroma reduced until it fits the gamut."""
    def raw(c):
        a, b = c * math.cos(H), c * math.sin(H)
        l = (L + .3963377774 * a + .2158037573 * b) ** 3
        m = (L - .1055613458 * a - .0638541728 * b) ** 3
        s = (L - .0894841775 * a - 1.291485548 * b) ** 3
        return (4.0767416621 * l - 3.3077115913 * m + .2309699292 * s,
                -1.2684380046 * l + 2.6097574011 * m - .3413193965 * s,
                -.0041960863 * l - .7034186147 * m + 1.707614701 * s)
    fits = lambda c: all(-1e-4 <= v <= 1.0001 for v in raw(c))
    if not fits(C):
        lo, hi = 0.0, C
        for _ in range(24):
            mid = (lo + hi) / 2
            lo, hi = (mid, hi) if fits(mid) else (lo, mid)
        C = lo
    return [gamma(max(0, v)) for v in raw(C)]


def luminance(rgb):
    r, g, b = map(linear, rgb)
    return .2126 * r + .7152 * g + .0722 * b


def contrast(a, b):
    x, y = sorted((luminance(a), luminance(b)), reverse=True)
    return (x + .05) / (y + .05)


# Machado, Oliveira and Fernandes 2009, severity 1.0, applied to linear RGB
CVD = {
    "protan": ((.152286, 1.052583, -.204868), (.114503, .786281, .099216), (-.003882, -.048116, 1.051998)),
    "deutan": ((.367322, .860646, -.227968), (.280085, .672501, .047413), (-.01182, .04294, .968881)),
    "tritan": ((1.255528, -.076749, -.178779), (-.078411, .930809, .147602), (.004733, .691367, .3039)),
}


def simulate(rgb, kind):
    lin = [linear(c) for c in rgb]
    return [gamma(min(1, max(0, sum(m * c for m, c in zip(row, lin))))) for row in CVD[kind]]


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("colors", nargs="+")
    ap.add_argument("--name", default="brand")
    ap.add_argument("--css", action="store_true")
    ap.add_argument("--contrast", action="store_true")
    ap.add_argument("--cvd", action="store_true")
    a = ap.parse_args()
    colors = [parse(c) for c in a.colors]
    white, black = [1, 1, 1], [0, 0, 0]

    if a.contrast:
        if len(colors) != 2:
            raise SystemExit("--contrast needs two colours")
        r = contrast(*colors)
        print(f"{r:.2f}:1  text {'ok' if r >= 4.5 else 'FAILS 4.5'}  large text and controls {'ok' if r >= 3 else 'FAILS 3'}")
        return
    if a.cvd:
        print(f"{'pair':<20}{'normal':>8}" + "".join(f"{k:>8}" for k in CVD) + "   (OKLab distance x100, below 8 is hard to tell apart)")
        for (n1, c1), (n2, c2) in itertools.combinations(zip(a.colors, colors), 2):
            d = [math.dist(oklab(c1), oklab(c2))] + [math.dist(oklab(simulate(c1, k)), oklab(simulate(c2, k))) for k in CVD]
            print(f"{n1 + ' ' + n2:<20}" + "".join(f"{x * 100:7.1f}{'!' if x < .08 else ' '}" for x in d))
        return

    L0, A, B = oklab(colors[0])
    C0, H = math.hypot(A, B), math.atan2(B, A)
    near = min(range(len(STEPS)), key=lambda i: abs(LIGHT[i] - L0))
    scale = C0 / CHROMA[near]
    if not a.css:
        print(f"start {to_hex(colors[0])}  L {L0:.3f}  C {C0:.3f}  H {math.degrees(H) % 360:.0f}  kept at step {STEPS[near]}\n")
        print("step  hex      on white  on black")
    for i, step in enumerate(STEPS):
        rgb = colors[0] if i == near else from_oklch(LIGHT[i], CHROMA[i] * scale, H)
        rgb = parse(to_hex(rgb))
        print(f"  --{a.name}-{step}: {to_hex(rgb)};" if a.css
              else f"{step:>4}  {to_hex(rgb)}  {contrast(rgb, white):7.2f}  {contrast(rgb, black):8.2f}")


main()
