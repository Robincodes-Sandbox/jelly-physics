#!/usr/bin/env python3
"""The bodies' texture from target/inspect/<scenario>/parts-<s>.bin, written to public/inspect/<scenario>/body.csv: each
second, per flat and material, the voids (empty pixels with the material left, right and somewhere above: a crack or a
pocket inside the body), the share of its pixels holding two or more particles, the share of its particles submerged
(a liquid somewhere above in the column) and its mean speed there. python3 tools/inspect-body.py [scenario ...]"""
import sys
from pathlib import Path
import numpy as np

D, H, W = 0.015, 256, 408
RAW, OUT = Path('target/inspect'), Path('public/inspect')
NAMES = ['air', 'rock', 'water', 'sand', 'brine', 'oil', 'crude', 'lava', 'gravel', 'soil', 'snow', 'wood', 'brick', 'tar',
         'honey', 'ice', 'salt']
LIQUID = {2, 4, 5, 6, 7, 13, 14}


def load(path):
    a = np.fromfile(path, dtype=np.float32).reshape(-1, 8)
    px = np.clip(np.floor(a[:, 0] / D).astype(int), 0, W - 1)
    py = np.floor(a[:, 1] / D).astype(int)
    f = np.clip((py - 4) // H, 0, 4)  # the floor's top bounds a band: spray pins under the next one's floor
    return px, np.clip(py - f * H, 0, H - 1), f, a[:, 4].astype(int), np.hypot(a[:, 2], a[:, 3])


def rows(sc):
    out = []
    for s in sorted(int(p.stem.split('-')[1]) for p in (RAW / sc).glob('parts-*.bin')):
        px, py, f, m, v = load(RAW / sc / f'parts-{s}.bin')
        for flat in range(int(f.max()) + 1):
            on = f == flat
            liq = np.zeros((H, W), int)
            sel = on & np.isin(m, list(LIQUID))
            np.add.at(liq, (py[sel], px[sel]), 1)
            lab = np.flip(np.maximum.accumulate(np.flip(liq > 0, 0), 0), 0)  # a liquid at or above, in the column
            for mat in np.unique(m[on]):
                sel = on & (m == mat)
                g = np.zeros((H, W), int)
                np.add.at(g, (py[sel], px[sel]), 1)
                b = g > 0
                above = np.flip(np.maximum.accumulate(np.flip(b, 0), 0), 0)
                void = ~b & np.roll(b, 1, 1) & np.roll(b, -1, 1) & np.roll(above, -1, 0)
                wet = lab[py[sel], px[sel]] if mat not in LIQUID else np.zeros(sel.sum(), bool)
                vs = v[sel]
                out.append((s, flat, NAMES[mat] if mat < len(NAMES) else str(mat), 100 * void.sum() / max(1, b.sum() + void.sum()),
                            100 * (g >= 2).sum() / max(1, b.sum()), 100 * wet.mean(), vs[wet].mean() if wet.any() else 0.0))
    return out


def main(names):
    names = names or sorted(p.name for p in RAW.iterdir() if any(p.glob('parts-*.bin')))
    for sc in names:
        r = rows(sc)
        with open(OUT / sc / 'body.csv', 'w') as fh:
            fh.write('t,flat,material,voids_pct,packed_pct,wet_pct,wet_v\n')
            for t, f, m, a, b, c, d in r:
                fh.write(f'{t},{f},{m},{a:.2f},{b:.2f},{c:.2f},{d:.4f}\n')
        print(sc, len(r), 'rows')


if __name__ == '__main__':
    main(sys.argv[1:])
