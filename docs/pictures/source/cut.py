"""Cuts what film.mjs and titles.mjs took into the pictures of the README.   python cut.py <film folder> <docs/pictures>"""
import sys
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path
from PIL import Image

film, out = Path(sys.argv[1]), Path(sys.argv[2])
# name: part of the window to show (in its own pixels, None for all), width, speed, and how long the last picture stands.
CLIPS = {
    'build': (None, 1200, 1.35, 2600),
    'team': (None, 1104, 1.0, 3500),
    'changes': ((740, 289, 1200, 690), 760, 1.15, 2200),
    'question': ((332, 40, 1112, 690), 760, 1.0, 1400),
    'window': ((765, 45, 1200, 424), 760, 1.0, 2200),
    'night': ((332, 40, 1112, 690), 760, 1.0, 2200),
    'themes': (None, 1000, 1.0, 1400),
}


def save(frames, name, quality, still=1.0):
    """Equal pictures in a row become one that stands longer."""
    kept, ms = [], []
    for im, d in frames:
        if kept and kept[-1].tobytes() == im.tobytes():
            ms[-1] += d
        else:
            kept.append(im)
            ms.append(d)
    kept[0].save(out / f'{name}.webp', save_all=True, append_images=kept[1:], duration=ms, loop=0, quality=quality, method=5)
    # For readers who don't want motion, the moment that says the most.
    kept[round(still * (len(kept) - 1))].save(out / f'{name}.png', optimize=True)
    return f'{name}: {len(kept)} pictures, {sum(ms) / 1000:.1f} s, {(out / f"{name}.webp").stat().st_size // 1024} KB'


def clip(name):
    box, width, speed, last = CLIPS[name]
    shots = sorted((film / 'film' / name).glob('*.jpg'))
    at = [int(p.stem) / speed for p in shots]
    frames, t = [], 0
    while t <= at[-1]:
        i = max(k for k, a in enumerate(at) if a <= t or k == 0)
        frames.append(i)
        t += 90
    done = {}
    for i in set(frames):
        im = Image.open(shots[i]).convert('RGB')
        if box:
            im = im.crop([round(v * 1.5) for v in box])
        done[i] = im.resize((width, round(im.height * width / im.width)), Image.LANCZOS)
    return save([(done[i], 90) for i in frames[:-1]] + [(done[frames[-1]], last)], name, 72 if name == 'team' else 82, {'question': 0.6, 'team': 0.3}.get(name, 1.0))


def banner(_):
    shots = sorted((film / 'titles' / 'banner').glob('*.png'))
    return save([(Image.open(p).convert('RGB'), 62) for p in shots[:-1]] + [(Image.open(shots[-1]).convert('RGB'), 6000)], 'banner', 86)


if __name__ == '__main__':
    with ProcessPoolExecutor(4) as pool:
        jobs = [pool.submit(clip, n) for n in CLIPS if (film / 'film' / n).is_dir()] + [pool.submit(banner, 0)]
        for j in jobs:
            print(j.result())
    for p in (film / 'titles').glob('*.png'):
        Image.open(p).convert('RGB').save(out / f'title-{p.stem}.webp', quality=88, method=6)
