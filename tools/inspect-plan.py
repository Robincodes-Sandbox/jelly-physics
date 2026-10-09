#!/usr/bin/env python3
"""The flow across the depth seen from above (ADR 0050): python3 tools/inspect-plan.py [scenario ...] [--every s]; every
scenario with more than one flat and its crossing recorded when none is named. Into public/inspect/<scenario>/plan.png,
a panel a second (or every s) side by side, each the (x, depth) plane:

  rows     the flats, the front at the bottom, one row a flat; x is physical, metres from the middle, the back flats
           spanning twice the front's width
  colour   the sea's level over its start in each 0.3 m of x: red up, blue down, 5 cm full; dark where no sea, brown
           where the bed stands over the sea
  white    the liquid's mean velocity along x in the top 10 rows of its column, physical (a back flat's speeds are
           twice its own: Froude scaling at twice the size, time the same)
  yellow   the crossing's discharge between the two flats over that second, mean over the pair's ticks; up is toward
           the back

and plan.csv: t, flat, x_m, level_m, u_m_s, and q_m2_s toward the next flat (blank on the back flat)."""
import csv, json, re, sys
from collections import defaultdict
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

ROOT, RAW = Path('public/inspect'), Path('target/inspect')
S, LEVEL, MID, W, WALL, STRIDE = [0.015, 0.03], [40, 46], 204, 408, 4, 256
BIN, SPAN = 0.3, 6.3  # metres a bin, half the plane's width
NAMES = ['air'] + re.findall(r'^name = "(\w+)"', open('data/materials.toml').read(), re.M)
LIQUID = [NAMES.index(n) for n in ('water', 'brine', 'oil', 'crude', 'lava', 'tar', 'honey') if n in NAMES]
CELL, ROW = 14, 38  # pixels a bin across, a flat's row tall


def s_of(f):
    return S[0] if f == 0 else S[1]


def bins():
    return np.arange(-SPAN, SPAN + 1e-9, BIN)


def surface(name, k):
    """t -> flat -> column -> (liquid top, bed top) from tops.csv."""
    out = defaultdict(lambda: defaultdict(dict))
    for r in csv.DictReader(open(ROOT / name / 'tops.csv')):
        out[float(r['t'])][int(r['flat'])][int(r['col'])] = (int(r['liquid']), max(int(r['soil']), int(r['grain'])))
    return out


def flow(name, s, k, tops):
    """Per flat and bin at second s: mean x velocity of the liquid within 10 rows of its column's top, physical."""
    a = np.fromfile(RAW / name / f'parts-{s}.bin', dtype=np.float32).reshape(-1, 8)
    y = a[:, 1] / S[0] - WALL
    f = np.clip(np.floor(y / STRIDE).astype(int), 0, k - 1)
    col = np.clip(np.floor(a[:, 0] / S[0]).astype(int), 0, W - 1)
    row = y - f * STRIDE
    liq = np.isin(a[:, 4].astype(int), LIQUID)
    e = bins()
    u = np.full((k, len(e) - 1), np.nan)
    for fl in range(k):
        top = np.array([tops.get(fl, {}).get(c, (-1, -1))[0] for c in range(W)])
        sel = liq & (f == fl) & (row >= top[col] - 10) & (top[col] >= 0)
        x = (col[sel] - MID) * s_of(fl)
        v = a[sel, 2] * (1 if fl == 0 else 2)
        i = np.digitize(x, e) - 1
        for b in range(len(e) - 1):
            m = i == b
            if m.sum() >= 3:
                u[fl, b] = v[m].mean()
    return u


def discharge(name, k, every):
    """(second, pair) -> bin -> mean q over the pair's ticks in that window."""
    path = RAW / name / 'units.csv'
    if not path.exists():
        return {}
    ticks = defaultdict(set)
    tot = defaultdict(lambda: np.zeros(len(bins()) - 1))
    e = bins()
    for r in csv.DictReader(open(path)):
        t, p = int(r['tick']) / 60.0, int(r['pair'])
        w = int(np.ceil(t / every) * every)
        ticks[(w, p)].add(int(r['tick']))
        b = np.digitize((int(r['u']) - MID) * S[1], e) - 1
        if 0 <= b < len(e) - 1:
            tot[(w, p)][b] += float(r['q'])
    # A pair crosses one tick in k - 1: its mean is over the ticks it had, every tick of the window divided among the pairs.
    n = {wp: max(every * 60 / (k - 1), 1) for wp in tot}
    return {wp: tot[wp] / n[wp] for wp in tot}


def level(tops, k):
    e = bins()
    out = np.full((k, len(e) - 1), np.nan)
    bed = np.zeros((k, len(e) - 1), bool)
    for fl in range(k):
        cols = tops.get(fl, {})
        x = np.array([(c - MID) * s_of(fl) for c in cols])
        lv = np.array([(v[0] - LEVEL[min(fl, 1)]) * s_of(fl) if v[0] >= 0 and v[0] >= v[1] else np.nan for v in cols.values()])
        dry = np.array([v[1] >= LEVEL[min(fl, 1)] and v[1] > v[0] for v in cols.values()])
        i = np.digitize(x, e) - 1
        for b in range(len(e) - 1):
            m = i == b
            if m.any():
                if np.isfinite(lv[m]).any():
                    out[fl, b] = np.nanmean(lv[m])
                bed[fl, b] = dry[m].mean() > 0.5
    return out, bed


def panel(lv, bed, u, q, k, title):
    nb = lv.shape[1]
    im = Image.new('RGB', (nb * CELL + 8, k * ROW + 22), (18, 19, 22))
    g = ImageDraw.Draw(im)
    g.text((4, 2), title, fill=(220, 220, 225))
    y0 = 18
    for fl in range(k):
        yy = y0 + (k - 1 - fl) * ROW
        for b in range(nb):
            x = 4 + b * CELL
            v = lv[fl, b]
            if bed[fl, b]:
                c = (92, 70, 48)
            elif np.isfinite(v):
                a = float(np.clip(v / 0.05, -1, 1))
                c = (int(255 if a > 0 else 255 * (1 + a)), int(255 * (1 - abs(a))), int(255 if a < 0 else 255 * (1 - a)))
                c = tuple(int(30 + 0.75 * ch) for ch in c)
            else:
                c = (34, 35, 40)
            g.rectangle([x, yy + 4, x + CELL - 2, yy + ROW - 10], fill=c)
            if np.isfinite(u[fl, b]) and abs(u[fl, b]) > 0.005:
                cx, cy, d = x + CELL / 2 - 1, yy + ROW / 2 - 3, float(np.clip(u[fl, b] / 0.5, -1, 1)) * (CELL / 2)
                g.line([cx - d, cy, cx + d, cy], fill=(240, 240, 240), width=1)
                g.rectangle([cx + d - 1, cy - 1, cx + d + 1, cy + 1], fill=(240, 240, 240))
        g.text((nb * CELL - 10, yy + ROW - 12), f'{fl}', fill=(110, 112, 120))
    for p in range(k - 1):
        qq = q.get(p)
        if qq is None:
            continue
        yb = y0 + (k - 1 - p) * ROW + 2  # the gap between flat p's row and flat p + 1's, above it
        for b in range(nb):
            if abs(qq[b]) > 1e-4:
                x = 4 + b * CELL + CELL / 2 - 1
                d = float(np.clip(qq[b] / 0.02, -1, 1)) * 9
                g.line([x, yb, x, yb - d], fill=(240, 200, 40), width=2)
    return im


def run(name, k, every):
    raw = sorted(int(p.stem.split('-')[1]) for p in (RAW / name).glob('parts-*.bin'))
    secs = [s for s in raw if s % every == 0 and s > 0]
    tops = surface(name, k)
    q = discharge(name, k, every)
    ims, out = [], ['t,flat,x_m,level_m,u_m_s,q_m2_s']
    xs = (bins()[:-1] + bins()[1:]) / 2
    for s in secs:
        lv, bed = level(tops.get(float(s), {}), k)
        u = flow(name, s, k, tops.get(float(s), {}))
        qs = {p: q[(s, p)] for p in range(k - 1) if (s, p) in q}
        ims.append(panel(lv, bed, u, qs, k, f'{s} s'))
        for fl in range(k):
            for b, x in enumerate(xs):
                qv = qs[fl][b] if fl in qs else np.nan
                if np.isfinite(lv[fl, b]) or np.isfinite(u[fl, b]):
                    out.append(f'{s},{fl},{x:.2f},{lv[fl, b]:.4f},{u[fl, b]:.4f},{"" if not np.isfinite(qv) else f"{qv:.5f}"}')
    if not ims:
        return 0
    per = 4
    rows = [ims[i:i + per] for i in range(0, len(ims), per)]
    w, h = ims[0].size
    sheet = Image.new('RGB', (w * min(per, len(ims)), h * len(rows)), (12, 12, 14))
    for r, line in enumerate(rows):
        for c, im in enumerate(line):
            sheet.paste(im, (c * w, r * h))
    sheet.save(ROOT / name / 'plan.png')
    open(ROOT / name / 'plan.csv', 'w').write('\n'.join(out) + '\n')
    return len(ims)


def main(args):
    every = 1
    if '--every' in args:
        i = args.index('--every')
        every = int(args[i + 1])
        args = args[:i] + args[i + 2:]
    scen = {s['name']: s for s in json.load(open(ROOT / 'scenarios.json'))}
    names = args or [n for n in sorted(p.name for p in ROOT.iterdir() if (RAW / p.name / 'units.csv').exists())]
    for n in names:
        k = scen[n]['flats'] if n in scen else 1 + max(int(r['flat']) for r in csv.DictReader(open(ROOT / n / 'tops.csv')))
        if k < 2:
            continue
        print(f'{n}: {run(n, k, every)} panels')


if __name__ == '__main__':
    main(sys.argv[1:])
