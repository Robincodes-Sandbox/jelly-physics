#!/usr/bin/env python3
"""Reads what crates/harness/examples/jitter.rs recorded (pixel-game-4#140) and prints the tables, writes
<out>/{report.json,heat.png,diff.mp4,...}.   python3 tools/jitter-analyse.py <raw dir> <out dir>"""
import json, subprocess, sys
from pathlib import Path
import numpy as np
from PIL import Image

raw, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
M = json.load(open(raw / 'meta.json'))
HZ, S, T = M['hz'], M['pixel_m'], M['ticks']
cx, cy, W, H = M['crop']
FH = M['h']
D0, D1 = M['drop']
PHI = None
mat = M.get('material', 'sand')
toml = open('data/materials.toml').read().split('[[material]]')
props = {}
for blk in toml:
    if f'name = "{mat}"' in blk:
        for line in blk.splitlines():
            k, _, v = line.partition('=')
            k = k.strip()
            if k in ('density_kg_m3', 'friction_angle_deg', 'cohesion_pa', 'youngs_modulus_pa'):
                props[k] = float(v.split('#')[0].strip())
if M.get('cohesion_pa') is not None:
    props['cohesion_pa'] = M['cohesion_pa']
PHI = props.get('friction_angle_deg', 0.0)
R = {'material': mat, 'props': props}

frames = np.fromfile(raw / 'frames.bin', dtype=np.uint8).reshape(T, H, W, 3)
# particles: variable count per tick
buf = np.fromfile(raw / 'parts.bin', dtype=np.uint8)
parts, o = [], 0
for t in range(T):
    n = int(buf[o:o + 4].view(np.uint32)[0]); o += 4
    parts.append(buf[o:o + 16 * n].view(np.float32).reshape(n, 4)); o += 16 * n
sbuf = np.fromfile(raw / 'sleep.bin', dtype=np.uint8)
sleep, o = [], 0
for t in range(T):
    n = int(sbuf[o:o + 4].view(np.uint32)[0]); o += 4
    sleep.append(sbuf[o:o + n]); o += n
S0 = M.get('start', 0)
frames, parts, sleep = frames[S0:], parts[S0:], sleep[S0:]
T -= S0; D0 -= S0; D1 -= S0
n0 = len(parts[0])
assert all(len(p) == n0 for p in parts[:D0]), 'particle count changed before the drop'
# the background: the colour of the crop's top-left pixel (sky), lit or not it is the same pixel value there
bg = frames[0, 0, 0].astype(int)

def matter(f):
    return np.abs(f.astype(int) - bg).sum(-1) > 12

def depth(mask, cap=8):
    """Chebyshev distance from air inside the crop (below it is floor, taken as matter, the sides as air)."""
    d = np.zeros(mask.shape, np.int8)
    cur = mask.copy()
    for k in range(1, cap + 1):
        p = np.pad(cur, 1, constant_values=False)
        p[-1, :] = True  # the floor under the crop
        p[-1, 0] = p[-1, -1] = True
        er = cur.copy()
        for dy in (-1, 0, 1):
            for dx in (-1, 0, 1):
                er &= p[1 + dy:1 + dy + cur.shape[0], 1 + dx:1 + dx + cur.shape[1]]
        d[er] = k
        cur = er
        if not cur.any(): break
    d[mask & (d == 0)] = 0
    return d  # 0 on air and matter touching air (k=0 means in mask but touching air); caller combines with mask

def enclosed(m, reach=6):
    """Air pixels with matter within `reach` pixels in all four directions: holes in the picture of the matter."""
    def look(dy, dx):
        acc = np.zeros_like(m)
        for k in range(1, reach + 1):
            sh = np.zeros_like(m)
            ys, xs = slice(max(0, -dy * k), H - max(0, dy * k)), slice(max(0, -dx * k), W - max(0, dx * k))
            yd, xd = slice(max(0, dy * k), H - max(0, -dy * k)), slice(max(0, dx * k), W - max(0, -dx * k))
            sh[ys, xs] = m[yd, xd]
            acc |= sh
        return acc
    return ~m & look(0, 1) & look(0, -1) & look(1, 0) & look(-1, 0)

raw_masks = np.stack([matter(f) for f in frames])
holes = np.stack([enclosed(m) for m in raw_masks])
masks = raw_masks | holes
dep = np.stack([depth(m) for m in masks])  # 0 surface-touching, k deeper
dep = np.where(masks, dep + 1, 0).astype(np.int8)  # 1 = touches air, 0 = air

# change per frame pair
diff = np.abs(frames[1:].astype(np.int16) - frames[:-1].astype(np.int16)).sum(-1)
chg = diff > 0
vis = diff >= 12
um = masks[1:] | masks[:-1]
dd = dep[1:]
dd = np.where(masks[1:], dd, 1)  # pixels that stopped being matter count as surface

# surface slope per column (top row of matter), and whether a surface pixel sits on a slope steeper than phi
def top_profile(m):
    has = m.any(0)
    t = np.where(has, m.argmax(0), H)
    return (H - t).astype(float)  # height in px above the crop bottom

def slope_deg(m, k=5):
    h = top_profile(m)
    g = np.zeros(W)
    for x in range(k, W - k):
        g[x] = np.degrees(np.arctan2(abs(h[x + k] - h[x - k]), 2 * k))
    return g

bands = {'surface (<=3 px)': (1, 3), 'mid (4-5)': (4, 5), 'interior (>5)': (6, 99)}
T1 = D0 - 1  # frame pairs before the drop
series = {}
slopes = np.stack([slope_deg(m) for m in masks[::10]]) if False else None
steep = np.zeros((T - 1, W), bool)
for t in range(T - 1):
    if t % 5 == 0:
        sg = slope_deg(masks[t + 1])
    steep[t] = sg > PHI
rowsel = {}
sb = (dd >= 1) & (dd <= 3) & um
series['surface, slope > phi'] = (sb & steep[:, None, :], )
series['surface, slope <= phi'] = (sb & ~steep[:, None, :], )
series['mid (4-5)'] = (um & (dd >= 4) & (dd <= 5), )
series['interior (>5)'] = (um & (dd >= 6), )
series['all sand'] = (um, )

def frac(sel, c):
    n = sel.reshape(T - 1, -1).sum(1)
    k = (sel & c).reshape(T - 1, -1).sum(1)
    return np.where(n > 0, k / np.maximum(n, 1), 0.0), n

res = {}
for name, (sel,) in series.items():
    f, n = frac(sel, chg)
    fv, _ = frac(sel, vis)
    res[name] = {'any': f, 'visible': fv, 'n': n}

def settle_time(f, thr, end):
    bad = np.nonzero(f[:end] > thr)[0]
    return None if len(bad) and bad[-1] >= end - 1 else (0.0 if not len(bad) else (bad[-1] + 1) / HZ)

print(f'== {mat}: E {props.get("youngs_modulus_pa")} Pa, rho {props.get("density_kg_m3")}, phi {PHI} deg, cohesion {props.get("cohesion_pa")} Pa; {n0} particles, {T / HZ:.1f} s, drop at {D0 / HZ:.1f} s')
print('change share (% of that band\'s pixels whose colour changed since the last tick), mean over windows; v = change of 12+ summed RGB')
wins = [(0, 1), (1, 2), (2, 4), (4, 7), (7, 10), (10, 15), (15, 20)]
print(f'{"band":24s}' + ''.join(f'{a:>2d}-{b:<2d}s ' for a, b in wins))
R['share'] = {}
for name, d in res.items():
    row = [100 * d['any'][a * HZ:b * HZ].mean() for a, b in wins]
    rowv = [100 * d['visible'][a * HZ:b * HZ].mean() for a, b in wins]
    R['share'][name] = {'any': row, 'visible': rowv, 'pixels_end': float(d['n'][D0 - 3])}
    print(f'{name:24s}' + ''.join(f'{v:7.2f} ' for v in row))
    print(f'{"  visible":24s}' + ''.join(f'{v:7.2f} ' for v in rowv))
print('time to settle (s; last tick before the drop with more than the share of the band changing)')
R['settle_s'] = {}
for name, d in res.items():
    st = [settle_time(d['any'], thr, T1) for thr in (0.05, 0.01, 0.001)]
    R['settle_s'][name] = st
    print(f'{name:24s} >5%: {st[0]}  >1%: {st[1]}  >0.1%: {st[2]}')

# ------- draw side versus solver: which particle each pixel shows (highest slot in the pixel, view.wgsl splat)
def tagmap(p):
    ix = np.floor(p[:, 0]).astype(int) - cx
    iy = FH - 1 - np.floor(p[:, 1]).astype(int) - cy
    ok = (ix >= 0) & (ix < W) & (iy >= 0) & (iy < H)
    tag = np.full((H, W), -1, np.int64)
    k = np.arange(len(p))
    np.maximum.at(tag, (iy[ok], ix[ok]), k[ok])
    return tag, ix, iy, ok

tags = []
disp = []  # per tick |dx| per particle (px)
prev = None
for t in range(D0):
    tg, *_ = tagmap(parts[t])
    tags.append(tg)
tags = np.stack(tags)
# validate the mapping: tagged pixels against the picture's matter
agree = ((tags >= 0) == masks[:D0]).mean()
filled = (masks[:D0] & (tags < 0)).sum((1, 2)).mean()
print(f'picture matter vs particle tags: agree {100 * agree:.2f}% of crop pixels; matter pixels with no particle in them (filled by the view) {filled:.0f} a frame')
R['tag_agree'] = float(agree)
R['filled_px'] = float(filled)

cls_names = ['colour changed, same particle shown (draw-side)', 'different particle shown, both moved < 0.02 px (boundary dither)',
             'different particle shown, moved >= 0.02 px (real motion)', 'pixel filled/emptied by the view (no particle either side)']
cls = np.zeros((D0 - 1, 4), np.int64)
cls_int = np.zeros((D0 - 1, 4), np.int64)
heat = np.zeros((H, W), np.int32)
for t in range(1, D0):
    a, b = tags[t - 1], tags[t]
    c = chg[t - 1] & um[t - 1]
    pa, pb = parts[t - 1], parts[t]
    mv = np.hypot(pb[:, 0] - pa[:, 0], pb[:, 1] - pa[:, 1])
    mvp = np.concatenate([mv, [0.0]])  # index -1 -> 0
    same = (a == b) & (a >= 0)
    ch_tag = (a != b)
    mvmax = np.maximum(mvp[a], mvp[b])
    k0 = c & same
    k1 = c & ch_tag & ((a >= 0) | (b >= 0)) & (mvmax < 0.02)
    k2 = c & ch_tag & ((a >= 0) | (b >= 0)) & (mvmax >= 0.02)
    k3 = c & (a < 0) & (b < 0)
    inter = dd[t - 1] >= 6
    for j, k in enumerate((k0, k1, k2, k3)):
        cls[t - 1, j] = k.sum()
        cls_int[t - 1, j] = (k & inter).sum()
    if t >= D0 - 10 * HZ:
        heat += c
print('where the changed pixels come from (all sand pixels / interior only), windows of the settle phase; counts a tick')
R['split'] = {}
for tag, arr in (('all', cls), ('interior', cls_int)):
    for a, b in ((0, 2), (4, 7), (10, 15), (15, 20)):
        s = arr[a * HZ:b * HZ].mean(0)
        tot = s.sum()
        R['split'][f'{tag} {a}-{b}s'] = {'per_tick': s.tolist(), 'share': (s / tot).tolist() if tot else [0] * 4}
        print(f'{tag:9s} {a:2d}-{b:2d}s total {tot:8.1f}  ' + '  '.join(f'{100 * v / max(tot, 1e-9):5.1f}%' for v in s))
print('   columns: ' + ' | '.join(cls_names))

# ------- particles
dep_ref = dep[D0 - 1]  # depth map just before the drop, for placing the particles
def pdepth(p, dmap):
    ix = np.floor(p[:, 0]).astype(int) - cx
    iy = FH - 1 - np.floor(p[:, 1]).astype(int) - cy
    ok = (ix >= 0) & (ix < W) & (iy >= 0) & (iy < H)
    d = np.zeros(len(p), np.int8)
    d[ok] = dmap[iy[ok], ix[ok]]
    return d
pd = pdepth(parts[D0 - 1], dep_ref)
pb_names = {'surface (<=3 px)': (1, 3), 'mid (4-5)': (4, 5), 'interior (>5)': (6, 99)}
def pct(x, q): return float(np.percentile(x, q)) if len(x) else float('nan')
print('particle speed m/s by depth, last 5 s before the drop (all ticks pooled)')
R['speed'] = {}
for name, (lo, hi) in pb_names.items():
    sel = (pd >= lo) & (pd <= hi)
    sp = np.concatenate([np.hypot(parts[t][sel, 2], parts[t][sel, 3]) for t in range(D0 - 5 * HZ, D0, 6)])
    R['speed'][name] = {'n': int(sel.sum()), 'median': pct(sp, 50), 'p90': pct(sp, 90), 'p99': pct(sp, 99), 'max': float(sp.max()) if len(sp) else 0}
    print(f'{name:20s} n {int(sel.sum()):6d}  median {pct(sp, 50):.4f}  p90 {pct(sp, 90):.4f}  p99 {pct(sp, 99):.4f}  max {R["speed"][name]["max"]:.3f}')
print('displacement over 1 s (px), pairs of ticks 1 s apart in the last 10 s before the drop')
R['disp1s'] = {}
for name, (lo, hi) in pb_names.items():
    sel = (pd >= lo) & (pd <= hi)
    ds = []
    for t in range(D0 - 10 * HZ, D0 - HZ, 15):
        a, b = parts[t][sel], parts[t + HZ][sel]
        ds.append(np.hypot(b[:, 0] - a[:, 0], b[:, 1] - a[:, 1]))
    ds = np.concatenate(ds)
    mover = ds > 0.1
    # typical speed of movers: displacement over a second as m/s
    ms = ds[mover] * S
    R['disp1s'][name] = {'median_px': pct(ds, 50), 'p90_px': pct(ds, 90), 'p99_px': pct(ds, 99), 'share_over_0.1px': float(mover.mean()), 'n_over_0.1px_per_sample': float(mover.sum()) / len(ds) * int(sel.sum()),
                         'mover_speed_m_s_median': pct(ms, 50), 'mover_speed_m_s_p90': pct(ms, 90)}
    r = R['disp1s'][name]
    print(f'{name:20s} median {r["median_px"]:.4f}  p90 {r["p90_px"]:.4f}  p99 {r["p99_px"]:.4f}  >0.1 px: {100 * r["share_over_0.1px"]:.2f}% = {r["n_over_0.1px_per_sample"]:.0f} of {int(sel.sum())}; movers {r["mover_speed_m_s_median"]:.4f} m/s median, {r["mover_speed_m_s_p90"]:.4f} p90')
asl = np.array([sleep[t][:n0].mean() for t in range(0, D0, HZ)])
R['asleep_share_by_s'] = asl.tolist()
print('share of particles asleep by second: ' + ' '.join(f'{100 * v:.0f}' for v in asl))

# the pile's slope after settling, against phi
mS = masks[D0 - 1]
h = top_profile(mS)
xs = np.nonzero(h > 0)[0]
sl = slope_deg(mS)
flank = [x for x in xs if 10 < x - xs[0] and 10 < xs[-1] - x and sl[x] > 5]
R['slope'] = {'max_deg': float(sl.max()), 'median_flank_deg': float(np.median(sl[flank])) if flank else None, 'height_px': float(h.max()), 'width_px': int(len(xs)), 'phi_deg': PHI}
print(f'pile after settling: {len(xs)} px wide, {h.max():.0f} px high, flank slope median {R["slope"]["median_flank_deg"]}, max {sl.max():.1f} deg; friction angle {PHI} deg')

# ------- heatmap of change counts, last 10 s before the drop
hm = heat.astype(float) / (10 * HZ)
img = np.zeros((H, W, 3), np.uint8)
g = np.clip(hm / max(hm.max(), 1e-9), 0, 1) ** 0.5
img[..., 0] = (255 * g).astype(np.uint8); img[..., 1] = (140 * g ** 2).astype(np.uint8); img[..., 2] = (40 * (1 - g)).astype(np.uint8)
base = (frames[D0 - 1] * 0.25).astype(np.uint8)
img = np.where(masks[D0 - 1][..., None] | (hm[..., None] > 0), img, base)
Image.fromarray(img).resize((W * 4, H * 4), Image.NEAREST).save(out / 'heat.png')
np.save(out / 'heat.npy', heat)
inter_now = dep[D0 - 1] >= 6
R['heat'] = {'max_share_of_ticks': float(hm.max()), 'interior_px': int(inter_now.sum()), 'interior_px_ever_changed': int(((heat > 0) & inter_now).sum()),
             'interior_mean_share_of_ticks': float(hm[inter_now].mean()), 'surface_mean_share_of_ticks': float(hm[(dep[D0 - 1] >= 1) & (dep[D0 - 1] <= 3)].mean())}
print('heat (last 10 s before drop):', R['heat'])

# ------- black dots (#141): holes in the picture of the matter (air-coloured pixels with matter on all four sides)
hc = holes.reshape(T, -1).sum(1)
vert = (holes & np.roll(holes, 1, 0)).reshape(T, -1).sum(1)  # a hole with a hole above it: the 1 x 2 marks
single = hc - 2 * vert  # rough: components of one pixel or longer runs
keep = np.zeros(T)
keep[:-1] = [(holes[t] & holes[t + 1]).sum() / max(holes[t].sum(), 1) for t in range(T - 1)]
nop = np.array([(holes[t] & (tags[t] < 0)).sum() for t in range(D0)])
hp = np.array([(holes[t] & (tags[t] >= 0)).sum() for t in range(D0)])
cols = frames[:D0][holes[:D0]]
R['holes'] = {'per_frame_by_window': {f'{a}-{b}s': float(hc[a * HZ:b * HZ].mean()) for a, b in wins}, 'after_drop_mean': float(hc[D0:].mean()),
              'vertical_pairs_share': float(vert[:D0].sum() / max(hc[:D0].sum(), 1)), 'no_particle_share': float(nop.sum() / max(hc[:D0].sum(), 1)),
              'with_particle_share': float(hp.sum() / max(hc[:D0].sum(), 1)), 'persist_next_tick_share_last10s': float(keep[D0 - 10 * HZ:D0 - 1].mean()),
              'mean_colour': cols.mean(0).tolist() if len(cols) else None, 'background': bg.tolist()}
print('holes (air-coloured pixels enclosed by matter within 6 px, the black dots): ' + json.dumps(R['holes']))
np.save(out / 'holes.npy', hc)

# ------- disturbance
tx, ty = M['tap']
tap_x = tx - cx  # crop px
pt = parts[D0 - 1][:n0]
# the drop point: the top of the pile under the tap
col = int(round(tap_x))
top_y = H - h[col] if h[col] > 0 else H / 2
print(f'disturbance: tap at crop x {tap_x:.0f}, pile top row {top_y:.0f}')
# radial front: for original particles, displacement from their pre-drop position
base_pos = parts[D0 - 1][:n0, :2]
# noise floor: displacement over 1 s before the drop
bx = base_pos[:, 0] - cx; by = FH - 1 - base_pos[:, 1] - cy
r = np.hypot(bx - tap_x, by - top_y)
bins = np.arange(0, 110, 10)
step = max(1, HZ // 30)
times = np.arange(D0, T, step)
dispx = np.stack([np.hypot(parts[t][:n0, 0] - base_pos[:, 0], parts[t][:n0, 1] - base_pos[:, 1]) for t in times])
sp_t = np.stack([np.hypot(parts[t][:n0, 2], parts[t][:n0, 3]) for t in times])
floor = np.percentile(np.stack([np.hypot(parts[t][:n0, 0] - parts[t - HZ][:n0, 0], parts[t][:n0, 1] - parts[t - HZ][:n0, 1]) for t in range(D0 - 5 * HZ, D0, 30)]), 99)
print(f'pre-drop 1 s displacement p99 {floor:.3f} px')
R['dist'] = {'floor_p99_px': float(floor), 'front': []}
print('radial arrival: first time (s after the tap starts) the median speed of the ring of original particles exceeds 0.02 m/s, and the ring\'s peak displacement from its pre-drop place')
front = []
for lo in bins[:-1]:
    sel = (r >= lo) & (r < lo + 10) & (pd >= 1)
    if sel.sum() < 20: continue
    med = np.median(sp_t[:, sel], 1)
    p90 = np.percentile(sp_t[:, sel], 90, axis=1)
    dm = np.percentile(dispx[:, sel], 90, axis=1)
    hit = np.nonzero(p90 > 0.05)[0]
    ta = (times[hit[0]] - D0) / HZ if len(hit) else None
    last = np.nonzero(p90 > 0.02)[0]
    tl = (times[last[-1]] - D0) / HZ if len(last) else 0
    front.append({'r_px': int(lo + 5), 'arrive_s': ta, 'still_s': tl, 'max_disp_p90_px': float(dm.max()), 'max_disp_px': float(dispx[:, sel].max()), 'peak_speed_p90': float(p90.max())})
    print(f'  r {lo:3d}-{lo + 10:3d} px  n {int(sel.sum()):6d}  p90 speed > 0.05 m/s first at {ta}  still (p90 < 0.02) from {tl:.2f} s  peak p90 speed {p90.max():.3f} m/s  p90 displacement max {dm.max():.2f} px  max {dispx[:, sel].max():.2f} px')
R['dist']['front'] = front
pts = [(f['r_px'], f['arrive_s']) for f in front if f['arrive_s'] is not None and f['arrive_s'] > 0]
if len(pts) >= 3:
    rr, tt = np.array(pts).T
    A = np.polyfit(tt, rr, 1)
    R['dist']['front_speed_m_s'] = float(A[0] * S)
    print(f'front speed from a straight fit of radius against arrival time: {A[0]:.1f} px/s = {A[0] * S:.3f} m/s; elastic sqrt(E/rho) = {np.sqrt(props["youngs_modulus_pa"] / props["density_kg_m3"]):.1f} m/s')
# changed-pixel radius and interior still time
rad = []
yy, xx = np.mgrid[0:H, 0:W]
rr_px = np.hypot(xx - tap_x, yy - top_y)
for t in range(D0 - 1, T - 1, step):
    c = chg[t] & (dd[t] >= 3)
    rad.append((t - D0 + 1, float(np.percentile(rr_px[c], 95)) if c.sum() > 5 else 0.0, int(c.sum())))
R['dist']['changed_radius_p95'] = rad
interior_after = res['interior (>5)']['any'][D0 - 1:]
for thr in (0.01, 0.001):
    bad = np.nonzero(interior_after > thr)[0]
    R['dist'][f'interior_still_s_{thr}'] = float((bad[-1] + 1) / HZ) if len(bad) else 0.0
print('interior colour change share after the drop (% , every 1 s mean): ' + ' '.join(f'{100 * interior_after[i:i + HZ].mean():.2f}' for i in range(0, len(interior_after), HZ)))
print('interior counted still after the drop (last tick above 1%, above 0.1%): ' + str((R['dist']['interior_still_s_0.01'], R['dist']['interior_still_s_0.001'])))
far = r > 50
mx = np.stack([np.hypot(parts[t][:n0, 0] - base_pos[:, 0], parts[t][:n0, 1] - base_pos[:, 1]) for t in times])
R['dist']['far_interior_max_disp_px'] = float(mx[:, far & (pd >= 6)].max()) if (far & (pd >= 6)).any() else None
R['dist']['far_interior_p99_disp_px'] = float(np.percentile(mx[-1][far & (pd >= 6)], 99)) if (far & (pd >= 6)).any() else None
print(f'interior particles more than 50 px from the tap: max displacement from pre-drop {R["dist"]["far_interior_max_disp_px"]} px, p99 at the end {R["dist"]["far_interior_p99_disp_px"]} px')

# time series CSV and plot data
np.savetxt(out / 'share.csv', np.stack([np.arange(T - 1) / HZ] + [100 * res[k]['any'] for k in res], 1), delimiter=',', header='t,' + ','.join(res), comments='', fmt='%.5f')
json.dump(R, open(out / 'report.json', 'w'), indent=1, default=float)

# ------- diff video: dim picture, changed pixels in orange, 4x, whole run at 30 fps (every 2nd tick)
vid = out / 'diff.mp4'
p = subprocess.Popen(['ffmpeg', '-y', '-loglevel', 'error', '-f', 'rawvideo', '-pix_fmt', 'rgb24', '-s', f'{W * 4}x{H * 4}', '-r', '30', '-i', '-', '-c:v', 'libx264', '-pix_fmt', 'yuv420p', '-crf', '20', str(vid)], stdin=subprocess.PIPE)
for t in range(1, T, 2):
    f = (frames[t] * 0.35).astype(np.uint8)
    c = chg[t - 1]
    f[c] = (255, 120, 20)
    f[(diff[t - 1] >= 12)] = (255, 255, 255)
    p.stdin.write(np.kron(f, np.ones((4, 4, 1), np.uint8)).tobytes())
p.stdin.close(); p.wait()
Image.fromarray(frames[D0 - 1]).resize((W * 4, H * 4), Image.NEAREST).save(out / 'last-settled.png')
print('wrote', out)
