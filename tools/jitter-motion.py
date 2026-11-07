#!/usr/bin/env python3
"""Motion of a settling heap from what crates/harness/examples/jitter.rs recorded (pixel-game-4#183), particles only.
python3 tools/jitter-motion.py <raw dir> [out.json]
At +5, +15 and +30 s after the pour stops (and each second between): the share of particles that moved more than
half a pixel over the last second, the share faster than 0.05 m/s, the share asleep, mean speed in the interior
(more than 5 px under its column's top) and on the slope (within 3 px of the top where the surface is steeper than
10 deg), and the repose angle (a line fitted to each flank's top between 20 and 80 % of the heap's height)."""
import json, sys
from pathlib import Path
import numpy as np

raw = Path(sys.argv[1])
M = json.load(open(raw / 'meta.json'))
HZ, T, T0, D0 = M['hz'], M['ticks'], M['start'], M['drop'][0]

def frames(path, width):
    """Offsets of each tick's record: u32 count then count x width bytes."""
    data = np.memmap(path, dtype=np.uint8, mode='r')
    offs, o = [], 0
    while o + 4 <= len(data):
        n = int(np.frombuffer(data[o:o + 4], dtype='<u4')[0])
        offs.append((o + 4, n))
        o += 4 + n * width
    return data, offs

pd, po = frames(raw / 'parts.bin', 16)
sd, so = frames(raw / 'sleep.bin', 1)

def parts(t):
    o, n = po[t]
    return np.frombuffer(pd[o:o + 16 * n], dtype='<f4').reshape(n, 4)

def asleep(t):
    o, n = so[t]
    return np.frombuffer(sd[o:o + n], dtype=np.uint8)

def tops(p):
    """Each column's highest particle, px, and the column of each particle."""
    col = np.floor(p[:, 0]).astype(int)
    c0 = col.min()
    top = np.full(col.max() - c0 + 1, -np.inf)
    np.maximum.at(top, col - c0, p[:, 1])
    return top, col - c0, c0

def repose(top):
    ok = np.isfinite(top)
    xs = np.arange(len(top))[ok]
    ys = top[ok] - np.nanmin(top[ok])
    h = ys.max()
    k = int(np.argmax(ys))
    out = []
    for side in (slice(0, k + 1), slice(k, len(xs))):
        x, y = xs[side], ys[side]
        m = (y > 0.2 * h) & (y < 0.8 * h)
        if m.sum() >= 4:
            out.append(abs(np.degrees(np.arctan(np.polyfit(x[m], y[m], 1)[0]))))
    return float(np.mean(out)) if out else float('nan'), float(h)

R = {'meta': M, 'at': {}}
last = min(D0 - 1, T - 1)
secs = [s for s in range(1, 1 + (last - T0) // HZ)]
print(f'{raw}: cohesion {M.get("cohesion_pa")} Pa, {M["material"]}, pour ends {T0 / HZ:.1f} s, {len(po)} ticks')
print(f'{"+s":>4} {"np":>6} {"moved>0.5px/s %":>16} {">0.05m/s %":>11} {"asleep %":>9} {"interior m/s":>13} {"slope m/s":>10} {"repose":>7} {"height px":>9}')
for s in secs:
    t = T0 + s * HZ
    if t > last:
        break
    p, q = parts(t), parts(t - HZ)
    n = min(len(p), len(q))
    p, q = p[:n], q[:n]
    sp = np.hypot(p[:, 2], p[:, 3])
    moved = np.hypot(*(p[:, :2] - q[:, :2]).T) > 0.5
    a = asleep(t)[:n].astype(bool)
    top, col, _ = tops(p)
    depth = top[col] - p[:, 1]
    grad = np.degrees(np.arctan(np.abs(np.gradient(np.where(np.isfinite(top), top, 0.0)))))
    interior = depth > 5
    slope = (depth <= 3) & (grad[col] > 10)
    ang, h = repose(top)
    row = {
        'np': int(n), 'moved_share': float(moved.mean()), 'fast_share': float((sp > 0.05).mean()),
        'asleep_share': float(a.mean()), 'interior_mps': float(sp[interior].mean()) if interior.any() else 0.0,
        'slope_mps': float(sp[slope].mean()) if slope.any() else 0.0, 'repose_deg': ang, 'height_px': h,
    }
    R['at'][s] = row
    if s in (1, 2, 3, 5, 10, 15, 20, 25, 30) or s == secs[-1]:
        print(f'{s:4d} {n:6d} {100 * row["moved_share"]:16.2f} {100 * row["fast_share"]:11.2f} {100 * row["asleep_share"]:9.1f} '
              f'{row["interior_mps"]:13.4f} {row["slope_mps"]:10.4f} {ang:7.1f} {h:9.1f}')
if len(sys.argv) > 2:
    json.dump(R, open(sys.argv[2], 'w'), indent=1)
