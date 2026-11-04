#!/usr/bin/env python3
"""Per-cell maps and detector series from the inspect dumps (pixel-game-4#160, #161; #162 stage H0).

python3 tools/pockets-map.py <scenario> [--bin px] [--png dir] [--from s] [--to s]

Reads target/inspect/<scenario>/parts-q<n>.bin (the inspect example run with PARTS_HZ=1: every particle a quarter
second as eight f32s, x, y, vx, vy, material, asleep, enthalpy J/kg from 20 C, mass units boiled away) and bins the
particles on play pixels (1.5 cm, `--bin` to change). Per sample it prints:

- matter KE (J/m of depth, by material), the largest speed and where;
- voids: empty bins enclosed by matter (flood fill from the box top through empty bins; bins empty in every sample
  are ground and block the fill), their count, the components born and died since the last sample, the largest;
- churn: share of a material's particles over 0.05 m/s;
- heights: each material's mean height and its 10th and 90th centiles (an inversion shows as a denser material's
  mean over a lighter one's);
- vapour: water's heat past its boiling point (the plateau, ADR 0057), J, and the hottest lava;
- per bin, with `--png`: four panels per sample (material, speed, voids, held vapour / temperature) into
  ~/Movies/jelly-hunt/<scenario>/ by default.
"""
import argparse, re, sys
from pathlib import Path
import numpy as np

def rows():
    # The few fields used here, from each [[material]] block (python3 here has no tomllib).
    out = []
    for block in open('data/materials.toml').read().split('[[material]]')[1:]:
        r = {}
        for k, v in re.findall(r'^(\w+)\s*=\s*([^#\n]+)', block, re.M):
            v = v.strip()
            if k == 'name':
                r[k] = v.strip('"')
            elif k == 'colour_rgb':
                r[k] = [int(x) for x in re.findall(r'\d+', v)][:3]
            else:
                try:
                    r[k] = float(v)
                except ValueError:
                    pass
        out.append(r)
    return out


ROWS = rows()
NAMES = {i + 1: r['name'] for i, r in enumerate(ROWS)}
ROW = {r['name']: r for r in ROWS}
DENS = {i + 1: r.get('density_kg_m3', 1000.0) for i, r in enumerate(ROWS)}
COL = {i + 1: r.get('colour_rgb', [200, 200, 200]) for i, r in enumerate(ROWS)}
REST = 0.05


def load(path):
    a = np.fromfile(path, dtype='<f4').reshape(-1, 8)
    return a[a[:, 1] > -0.5]


def voids(occ, ground):
    """Enclosed empty bins: empty, not ground, not reachable from the top row through empty non-ground bins."""
    h, w = occ.shape
    free = (~occ) & (~ground)
    seen = np.zeros_like(free)
    stack = [(h - 1, x) for x in range(w) if free[h - 1, x]]
    for y, x in stack:
        seen[y, x] = True
    while stack:
        y, x = stack.pop()
        for yy, xx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
            if 0 <= yy < h and 0 <= xx < w and free[yy, xx] and not seen[yy, xx]:
                seen[yy, xx] = True
                stack.append((yy, xx))
    return free & ~seen


def components(mask):
    lab = np.zeros(mask.shape, dtype=np.int32)
    n = 0
    h, w = mask.shape
    for y0, x0 in zip(*np.nonzero(mask)):
        if lab[y0, x0]:
            continue
        n += 1
        lab[y0, x0] = n
        st = [(y0, x0)]
        while st:
            y, x = st.pop()
            for yy, xx in ((y + 1, x), (y - 1, x), (y, x + 1), (y, x - 1)):
                if 0 <= yy < h and 0 <= xx < w and mask[yy, xx] and not lab[yy, xx]:
                    lab[yy, xx] = n
                    st.append((yy, xx))
    return lab, n


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument('scenario')
    ap.add_argument('--bin', type=float, default=0.015)
    ap.add_argument('--png', nargs='?', const='', default=None)
    ap.add_argument('--from', dest='t0', type=float, default=0.0)
    ap.add_argument('--to', dest='t1', type=float, default=1e9)
    ap.add_argument('--px', type=float, default=0.0075, help='world pixel, m (particle volume = (px/2)^2 per depth)')
    a = ap.parse_args()
    raw = Path('target/inspect') / a.scenario
    files = sorted(raw.glob('parts-q*.bin'), key=lambda p: int(p.stem[7:]))
    if not files:
        sys.exit(f'no parts-q*.bin in {raw}; run inspect with PARTS_HZ=1')
    samples = [(int(f.stem[7:]) / 4.0, load(f)) for f in files]
    samples = [(t, p) for t, p in samples if a.t0 <= t <= a.t1]
    xmax = max(p[:, 0].max() for _, p in samples)
    ymax = max(p[:, 1].max() for _, p in samples)
    W, H = int(xmax / a.bin) + 2, int(ymax / a.bin) + 4
    grids = []
    for t, p in samples:
        ix = np.clip((p[:, 0] / a.bin).astype(int), 0, W - 1)
        iy = np.clip((p[:, 1] / a.bin).astype(int), 0, H - 1)
        grids.append((ix, iy))
    # Ground: what is empty and enclosed in the first sample (terrain under and inside the start's matter); later
    # samples' voids are the empty bins enclosed beyond it.
    occ0 = np.zeros((H, W), dtype=bool)
    occ0[grids[0][1], grids[0][0]] = True
    ground = voids(occ0, np.zeros((H, W), dtype=bool))
    # A particle's mass per metre of depth: four particles to a world pixel (ADR 0015), density from the table.
    vol = (a.px / 2) ** 2
    out = Path(a.png) if a.png else Path.home() / 'Movies/jelly-hunt' / a.scenario
    if a.png is not None:
        out.mkdir(parents=True, exist_ok=True)
    prev = None
    water = next(k for k, v in NAMES.items() if v == 'water')
    cw = ROW['water']['specific_heat_j_kg_k']
    print('t      KE_J/m  by material                      vmax  at(x,y m)  mat    voids born died big  churn            heights(mean p10 p90 m)               vapour_J/m lava_T')
    for (t, p), (ix, iy) in zip(samples, grids):
        m = p[:, 4].astype(int)
        sp = np.hypot(p[:, 2], p[:, 3])
        mass = np.array([DENS.get(k, 1000.0) for k in m]) * vol
        ke = 0.5 * mass * sp ** 2
        occ = np.zeros((H, W), dtype=bool)
        occ[iy, ix] = True
        vd = voids(occ, ground)
        lab, n = components(vd)
        born = died = 0
        if prev is not None:
            plab, pn = prev
            born = sum(1 for c in range(1, n + 1) if not (plab[lab == c] > 0).any())
            died = sum(1 for c in range(1, pn + 1) if not (lab[plab == c] > 0).any())
        big = max((int((lab == c).sum()) for c in range(1, n + 1)), default=0)
        prev = (lab, n)
        mats = sorted(set(m.tolist()))
        kes = ' '.join(f'{NAMES[k][:4]}:{ke[m == k].sum():.2g}' for k in mats)
        j = int(np.argmax(sp))
        churn = ' '.join(f'{NAMES[k][:4]}:{(sp[m == k] > REST).mean():.2f}' for k in mats)
        hts = ' '.join(
            f'{NAMES[k][:4]}:{p[m == k, 1].mean():.2f}/{np.percentile(p[m == k, 1], 10):.2f}/{np.percentile(p[m == k, 1], 90):.2f}' for k in mats
        )
        hv = p[m == water, 6]
        vap = (np.maximum(hv - cw * 80.0, 0.0) * DENS[water] * vol).sum()
        lava = [k for k in mats if NAMES[k] == 'lava']
        lt = 20 + p[m == lava[0], 6].max() / ROW['lava']['specific_heat_j_kg_k'] if lava else float('nan')
        print(f'{t:5.2f} {ke.sum():8.3g}  {kes:32s} {sp[j]:5.2f}  {p[j,0]:.2f},{p[j,1]:.2f}  {NAMES[m[j]][:5]:5s} {int(vd.sum()):5d} {born:4d} {died:4d} {big:3d}  {churn:16s} {hts}  {vap:9.3g} {lt:6.0f}')
        if a.png is not None:
            png(out / f'{a.scenario}-{int(t * 4):03d}.png', p, ix, iy, m, sp, vd, ground, W, H, cw)
    if a.png is not None:
        print(f'maps: file://{out}/')


def png(path, p, ix, iy, m, sp, vd, ground, W, H, cw):
    from PIL import Image
    S = 3
    rgb = np.zeros((H, W, 3), dtype=np.float32)
    n = np.zeros((H, W), dtype=np.float32)
    np.add.at(n, (iy, ix), 1)
    for c in range(3):
        acc = np.zeros((H, W), dtype=np.float32)
        np.add.at(acc, (iy, ix), np.array([COL.get(k, [200, 200, 200])[c] for k in m], dtype=np.float32))
        rgb[..., c] = acc / np.maximum(n, 1)
    rgb[ground] = (60, 60, 60)
    mat = rgb.astype(np.uint8)
    smax = np.zeros((H, W), dtype=np.float32)
    np.maximum.at(smax, (iy, ix), sp)
    s = np.clip(np.log10(np.maximum(smax, 1e-3) / 1e-3) / 4.0, 0, 1)  # 1 mm/s to 10 m/s
    spd = np.stack([s * 255, (1 - abs(s - 0.5) * 2) * 255, (1 - s) * 255 * (n > 0)], -1).astype(np.uint8)
    spd[n == 0] = (0, 0, 0)
    vimg = np.full((H, W, 3), 245, dtype=np.uint8)
    vimg[n > 0] = (170, 170, 170)
    vimg[ground] = (60, 60, 60)
    vimg[vd] = (220, 0, 0)
    hot = np.zeros((H, W), dtype=np.float32)
    water = m == 2
    np.maximum.at(hot, (iy[water], ix[water]), np.maximum(p[water, 6] - cw * 80, 0) / 2.257e6)
    tl = np.zeros((H, W), dtype=np.float32)
    np.maximum.at(tl, (iy, ix), 20 + p[:, 6] / 1200.0)
    heat = np.stack([np.clip(tl / 1200, 0, 1) * 255, np.clip(hot, 0, 1) * 255, np.clip(hot, 0, 1) * 255], -1).astype(np.uint8)
    rows = [np.flipud(x) for x in (mat, spd, vimg, heat)]
    img = np.concatenate(rows, 1)
    Image.fromarray(img).resize((img.shape[1] * S, img.shape[0] * S), Image.NEAREST).save(path)


if __name__ == '__main__':
    main()
