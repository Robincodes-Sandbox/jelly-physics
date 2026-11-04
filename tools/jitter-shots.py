#!/usr/bin/env python3
"""Reads the screenshots tools/jitter-viewer.mjs took (SHOTS=1, pixel-game-4#140): per-frame change share of the
pile's interior, by distance band from the drop, and over time.   python3 tools/jitter-shots.py <shots dir> [out json]
Interior = pixels that differ from the empty scene's colour (the first shot's pixel there) at the settle's end, eroded
by 6 px. A change is any difference in RGB between consecutive screenshots. Frame times are host wall-clock."""
import json, sys
from pathlib import Path
import numpy as np
from PIL import Image

def binary_erosion(m, iterations=1):
    for _ in range(iterations):
        p = np.pad(m, 1, constant_values=False)
        m = p[1:-1, 1:-1] & p[:-2, 1:-1] & p[2:, 1:-1] & p[1:-1, :-2] & p[1:-1, 2:] & p[:-2, :-2] & p[2:, 2:] & p[:-2, 2:] & p[2:, :-2]
    return m

d = Path(sys.argv[1])
M = json.load(open(d / 'frames.json'))
F = M['frames']
n = len(F)
imgs = [np.asarray(Image.open(d / f'{i:05d}.png').convert('RGB')) for i in range(n)]
tags = [f['tag'] for f in F]
t = np.array([f['ms'] for f in F]) / 1000.0
t -= t[0]
sim = np.array([f['sim'] for f in F])
first = next(i for i, g in enumerate(tags) if g == 'drop')
settled = first - 1
# the pile: not the empty-scene colour. The empty scene is the first shot, before the hose has poured much.
pile = np.abs(imgs[settled].astype(np.int16) - imgs[0]).sum(-1) > 60
interior = binary_erosion(pile, iterations=6)
H, W = pile.shape
sx = M['sx']
tapx = (M['tap'][0] - M['clip']['x']) * sx
tapy = (M['tap'][2] - M['clip']['y']) * sx
yy, xx = np.mgrid[0:H, 0:W]
dist = np.hypot(xx - tapx, yy - tapy)
bands = [0, 100, 200, 300, 450, 10000]
band = np.digitize(dist, bands[1:-1])
area = interior.sum()
print(f'{d.name}: {n} shots over {t[-1]:.1f} s ({n / t[-1]:.1f} fps), sim {sim[-1]:.1f} s, interior {area} px of pile {pile.sum()}')
rows = []
for i in range(1, n):
    ch = (imgs[i] != imgs[i - 1]).any(-1) & interior
    rows.append(dict(i=i, tag=tags[i], t=t[i], sim=sim[i], dsim=sim[i] - sim[i - 1], share=ch.sum() / max(area, 1),
                     bands=[float(ch[band == b].sum() / max((interior & (band == b)).sum(), 1)) for b in range(len(bands) - 1)]))
def phase(tag, lo=None, hi=None):
    r = [x for x in rows if x['tag'] == tag and (lo is None or x['sim'] - s0[tag] >= lo) and (hi is None or x['sim'] - s0[tag] < hi)]
    return r
s0 = {g: next(x['sim'] for x in rows if x['tag'] == g) for g in set(tags[1:])}
def mean(r, k='share'): return float(np.mean([x[k] for x in r])) if r else float('nan')
print('settle phase, change share of interior per shot (shots are %.0f ms apart, sim advance per shot %.3f s):' % (1000 * np.mean(np.diff(t)), np.mean([x['dsim'] for x in rows])))
for lo, hi in [(0, 1), (1, 2), (2, 5), (5, 10), (10, 15), (15, 20)]:
    r = phase('settle', lo, hi)
    print(f'  settle {lo:2d}-{hi:2d} s  share {100 * mean(r):6.2f} %  ({len(r)} shots)')
print('after the drop, by sim seconds since the tap, share overall and by ring from the drop (<100, <200, <300, <450, beyond canvas px):')
for lo, hi in [(0, .5), (.5, 1), (1, 2), (2, 4), (4, 8), (8, 12), (12, 20)]:
    r = [x for x in rows if x['tag'] in ('drop', 'after') and lo <= x['sim'] - s0['drop'] < hi]
    b = [np.mean([x['bands'][k] for x in r]) * 100 if r else float('nan') for k in range(len(bands) - 1)]
    print(f'  {lo:4.1f}-{hi:4.1f} s  share {100 * mean(r):6.2f} %  rings ' + '  '.join(f'{v:5.2f}' for v in b) + f'  ({len(r)} shots)')
# settle time: the sim time after the tap when the share has stayed under 0.2 % for the rest of the run
after = [x for x in rows if x['tag'] in ('drop', 'after')]
lim = 0.002
last = max((x['sim'] - s0['drop'] for x in after if x['share'] > lim), default=0)
print(f'last shot with more than {100 * lim:.1f} % of the interior changing: {last:.1f} sim s after the tap')
json.dump(rows, open(sys.argv[2] if len(sys.argv) > 2 else d / 'rows.json', 'w'))
