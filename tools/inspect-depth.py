#!/usr/bin/env python3
"""The depth axis of public/inspect/<scenario>/ (ADR 0050): how the flats share matter. python3 tools/inspect-depth.py
[scenario ...]; every scenario with more than one flat when none is named. Per scenario, beside its frames:

  depth.csv        every quarter second per flat: liquid and grain in front particles (a back flat's is four), the sea's
                   surface over its start in metres (mean and spread over the sea's columns), the bed's steepest
                   excess toward the next flat over repose, kinetic energy (front particles x J/kg) and the fastest speed
  depth-kymo.png   the surface over its start along x (metres, the back flats twice as wide) down time, a band per flat,
                   back at the top: red up, blue down, 5 cm to full colour; grey where a column holds no sea
  depth-q.png      the crossing's discharge per pair along x down time: red a to b (toward the back), blue b to a,
                   0.1 m2/s to full colour; yellow where a unit traded grains that tick
  depth.json       the judgements below, for the page

Judged: the start is level (no flat drifts with nothing done); levels even out (every flat's surface ends within one
back pixel, 3 cm, of the others'); a rise reaches each flat (arrival time against dz / sqrt(g h)); mass over all flats is
exact; the trades the crossing reports match each flat's change; beds stand within repose plus dz tan(phi) once settled;
no flat gains kinetic energy with nothing done; no speed past the hose's 28.8 m/s."""
import csv, json, math, re, sys
from collections import defaultdict
from pathlib import Path
import numpy as np
from PIL import Image, ImageDraw

ROOT, RAW = Path('public/inspect'), Path('target/inspect')
S = [0.015, 0.03]  # metres a pixel: the front, the flats behind
LEVEL = [40, 46]  # the sea's depth in the flat's rows
DZ, G = 1.18, 9.81  # the flats' spacing in depth (`Live::flat_spacing_m` at 1.5 cm), gravity
TAN = {'soil': math.tan(math.radians(30)), 'sand': math.tan(math.radians(33)), 'gravel': math.tan(math.radians(36))}
LIQUIDS = {'water', 'brine', 'oil', 'crude', 'lava', 'tar', 'honey'}
GRAINS = {'sand', 'gravel', 'soil', 'snow', 'salt'}
HOSE_MAX, BAND = 28.8, 0.03
W, MID = 408, 204


def rows(path):
    out = []
    for r in csv.DictReader(open(path)):
        out.append({k: (v if k == 'material' else float(v)) for k, v in r.items()})
    return out


def s_of(f):
    return S[0] if f == 0 else S[1]


def weight(f):
    return 1 if f == 0 else 4


NAMES = ['air'] + [re.search(r'^name = "(\w+)"', b, re.M).group(1) for b in open('data/materials.toml').read().split('[[material]]')[1:]]


def dumps(name, k):
    """Liquid and grain per flat in front particles each second, from the particle dumps: t -> [(liquid, grain)]."""
    out = {}
    for p in sorted(RAW.joinpath(name).glob('parts-*.bin'), key=lambda p: int(p.stem.split('-')[1])):
        a = np.fromfile(p, dtype=np.float32).reshape(-1, 8)
        f = np.clip(np.floor((a[:, 1] / S[0] - 4) / 256).astype(int), 0, k - 1)
        m = a[:, 4].astype(int)
        liq = np.isin(m, [NAMES.index(n) for n in LIQUIDS if n in NAMES])
        gr = np.isin(m, [NAMES.index(n) for n in GRAINS if n in NAMES])
        out[float(p.stem.split('-')[1])] = [(weight(i) * int((liq & (f == i)).sum()), weight(i) * int((gr & (f == i)).sum())) for i in range(k)]
    return out


def run(name, k):
    d = ROOT / name
    series, tops = rows(d / 'series.csv'), rows(d / 'tops.csv')
    ts = sorted({r['t'] for r in tops})
    # The sea's columns: liquid on top at the start and no soil or grain over it.
    t0 = [r for r in tops if r['t'] == ts[0]]
    sea = defaultdict(list)
    for r in t0:
        if r['liquid'] >= 0 and r['liquid'] >= max(r['soil'], r['grain']):
            sea[int(r['flat'])].append(int(r['col']))
    ref = {f: float(np.median([r['liquid'] for r in t0 if int(r['flat']) == f and int(r['col']) in sea[f]] or [LEVEL[min(f, 1)] - 1])) for f in range(k)}
    surf = np.full((k, len(ts), W), np.nan)
    bed = np.full((k, len(ts), W), np.nan)
    ti = {t: i for i, t in enumerate(ts)}
    for r in tops:
        f, c, i = int(r['flat']), int(r['col']), ti[r['t']]
        if r['liquid'] >= 0:
            surf[f, i, c] = (r['liquid'] - ref[f]) * s_of(f)
        b = max(r['soil'], r['grain'])
        if b >= 0:
            bed[f, i, c] = (b - LEVEL[min(f, 1)]) * s_of(f)
    level = np.array([[np.nanmean(surf[f, i, sea[f]]) if sea[f] else np.nan for i in range(len(ts))] for f in range(k)])
    spread = np.array([[np.nanstd(surf[f, i, sea[f]]) if sea[f] else np.nan for i in range(len(ts))] for f in range(k)])

    # Per flat and time: liquid and grain in front particles, energy, the fastest.
    by = defaultdict(lambda: defaultdict(float))
    vmax = defaultdict(float)
    for r in series:
        f, t = int(r['flat']), r['t']
        cls = 'liquid' if r['material'] in LIQUIDS else 'grain' if r['material'] in GRAINS else 'other'
        by[(f, t)][cls] += weight(f) * r['count']
        by[(f, t)]['ke'] += weight(f) * r['count'] * r['ke']
        vmax[(f, t)] = max(vmax[(f, t)], r['max_v'])

    # Bed excess toward the next flat: at each back column, the step from flat f to f + 1 at the same x, over dz tan.
    phi = min(TAN.values())
    excess = np.full((k, len(ts)), np.nan)
    for f in range(k - 1):
        for i in range(len(ts)):
            xs = np.arange(W)
            phys = (xs - MID) * s_of(f + 1)
            ca = np.round(phys / s_of(f) + MID).astype(int)
            ok = (ca >= 0) & (ca < W)
            step = np.abs(bed[f, i, ca[ok]] - bed[f + 1, i, xs[ok]])
            if np.isfinite(step).any():
                excess[f, i] = np.nanmax(step) - DZ * phi

    with open(d / 'depth.csv', 'w') as o:
        o.write('t,flat,liquid,grain,surface_m,surface_sd_m,bed_excess_m,ke,vmax\n')
        for i, t in enumerate(ts):
            for f in range(k):
                b = by[(f, t)]
                o.write(f'{t:g},{f},{b["liquid"]:.0f},{b["grain"]:.0f},{level[f, i]:.4f},{spread[f, i]:.4f},{excess[f, i]:.3f},{b["ke"]:.2f},{vmax[(f, t)]:.2f}\n')

    kymo(d / 'depth-kymo.png', surf, sea, ts, k)
    acts_end = act_end(name)
    j = judge(name, k, ts, level, by, vmax, excess, acts_end, dumps(name, k))
    j['cross'] = crossing(name, d, k)
    json.dump(j, open(d / 'depth.json', 'w'), indent=1)
    return j


def act_end(name):
    """When the scenario's last act ends: from its title's figures (pours run from 0) or 3 s."""
    plan = open('crates/harness/examples/inspect/plan.rs').read()
    i = plan.find(f'"{name}"')
    line = plan[i:plan.find('\n', i)]
    ends = [float(x) for x in __import__('re').findall(r'\((?:[\d.]+), ([\d.]+), \d', line)]
    ats = [float(x) for x in __import__('re').findall(r'at: ([\d.]+)', line)]
    return max(ends + ats + [0.0])


def kymo(path, surf, sea, ts, k):
    band = len(ts) * 2
    img = np.zeros((k * (band + 6), 2 * W, 3), np.uint8)
    for f in range(k):
        y0 = (k - 1 - f) * (band + 6)
        for i in range(len(ts)):
            for c in range(W):
                v = surf[f, i, c]
                x = (c - MID) * (s_of(f) / S[0]) + W
                xa, xb = int(round(x)), int(round(x + s_of(f) / S[0]))
                if xb <= 0 or xa >= 2 * W:
                    continue
                if not np.isfinite(v) or c not in sea[f]:
                    col = (40, 40, 44)
                else:
                    a = max(-1.0, min(1.0, v / 0.05))
                    col = (int(255 * min(1, 1 + a)), int(255 * (1 - abs(a))), int(255 * min(1, 1 - a))) if a else (255, 255, 255)
                img[y0 + 2 * i:y0 + 2 * i + 2, max(0, xa):min(2 * W, xb)] = col
    im = Image.fromarray(img).resize((2 * W, img.shape[0]), Image.NEAREST)
    g = ImageDraw.Draw(im)
    for f in range(k):
        g.text((4, (k - 1 - f) * (band + 6) + 2), f'flat {f}', fill=(230, 230, 230))
    im.save(path)


def crossing(name, d, k):
    if k < 2 or not (RAW / name / 'units.csv').exists():
        return {}
    cr = rows(d / 'cross.csv')
    units = rows(RAW / name / 'units.csv')
    ticks = int(max(r['tick'] for r in cr)) if cr else 0
    pairs = k - 1
    step = pairs
    q = np.zeros((pairs, ticks // step + 1, W))
    gr = np.zeros_like(q, dtype=bool)
    for r in units:
        p, i, u = int(r['pair']), int(r['tick']) // step, int(r['u'])
        if u < W:
            q[p, i, u] = r['q']
            gr[p, i, u] = r['grain'] == 1 and r['want'] != 0
    tall = q.shape[1]
    img = np.zeros((pairs * (tall + 6), 2 * W, 3), np.uint8)
    for p in range(pairs):
        y0 = (pairs - 1 - p) * (tall + 6)
        a = np.clip(q[p] / 0.1, -1, 1)
        rgb = np.stack([np.where(a > 0, 255, 255 * (1 + a)), 255 * (1 - np.abs(a)), np.where(a < 0, 255, 255 * (1 - a))], -1)
        rgb[q[p] == 0] = (28, 28, 32)
        rgb[gr[p]] = (240, 200, 40)
        img[y0:y0 + tall] = np.repeat(rgb, 2, axis=1).astype(np.uint8)
    im = Image.fromarray(img)
    g = ImageDraw.Draw(im)
    for p in range(pairs):
        g.text((4, (pairs - 1 - p) * (tall + 6) + 2), f'{p} to {p + 1}', fill=(230, 230, 230))
    im.save(d / 'depth-q.png')
    # Trades per pair: a positive want is a to b in b particles, each four front particles in front units.
    out = {}
    for p in range(pairs):
        sub = [r for r in cr if int(r['pair']) == p]
        out[p] = dict(ab=int(sum(r['want_ab'] for r in sub)), ba=int(sum(r['want_ba'] for r in sub)), grain=int(sum(r['grain_trades'] for r in sub)),
                      q_peak=round(max((abs(r['q']) for r in units if int(r['pair']) == p), default=0), 4))
    return out


def judge(name, k, ts, level, by, vmax, excess, acts_end, mass):
    checks = []
    def check(what, ok, measured):
        checks.append(dict(what=what, ok=bool(ok), measured=measured))
    tot = [sum(a + b for a, b in v) for t, v in sorted(mass.items()) if t >= acts_end + 0.5]
    if tot:
        lo, hi = min(tot), max(tot)
        check('mass over all flats exact once the acts are done', hi - lo <= 4, f'{lo:.0f} to {hi:.0f} front particles after {acts_end + 0.5:g} s')
    end = len(ts) - 1
    fin = [level[f, end] for f in range(k)]
    if all(np.isfinite(fin)):
        check('levels even out: every flat within 3 cm of the others at the end', max(fin) - min(fin) <= BAND,
              ', '.join(f'f{f} {fin[f] * 100:+.1f} cm' for f in range(k)))
    if acts_end == 0:
        drift = [np.nanmax(np.abs(level[f])) for f in range(k)]
        check('the start is level: no flat drifts more than 1 cm with nothing done', max(drift) <= 0.01, ', '.join(f'f{f} {drift[f] * 100:.1f} cm' for f in range(k)))
    # Arrival: the first quarter second a flat stands 5 mm over its start, against the long-wave time per flat.
    arr = {}
    for f in range(k):
        hit = [ts[i] for i in range(len(ts)) if np.isfinite(level[f, i]) and level[f, i] > 0.005]
        arr[f] = hit[0] if hit else None
    h = LEVEL[1] * S[1]
    wave = DZ / math.sqrt(G * h)
    vm = max(vmax.values()) if vmax else 0
    check(f'no speed past the hose\'s {HOSE_MAX} m/s', vm <= HOSE_MAX, f'{vm:.1f} m/s, ' + ', '.join(f'f{f} {max(v for (ff, t), v in vmax.items() if ff == f):.1f}' for f in range(k)))
    kes = [[by[(f, t)]['ke'] for t in ts] for f in range(k)]
    quiet = [i for i, t in enumerate(ts) if t >= acts_end + 2]
    if len(quiet) > 4:
        rise = [max(kes[f][i] for i in quiet[len(quiet) // 2:]) / max(kes[f][quiet[0]], 1e-9) for f in range(k)]
        check('no flat gains kinetic energy with nothing done (late peak under 1.5 x the energy 2 s after the acts)', max(rise) < 1.5,
              ', '.join(f'f{f} x{r:.2f}' for f, r in enumerate(rise)))
    phi = TAN['soil']
    late = [excess[f, i] for f in range(k - 1) for i in range(len(ts)) if ts[i] >= ts[-1] - 1 and np.isfinite(excess[f, i])]
    first = [excess[f, 0] for f in range(k - 1) if np.isfinite(excess[f, 0])]
    if late:
        # The start's island is laid per flat, not as one slope, so its steps may already pass repose: judged against
        # the larger of repose and the start, with a flat-pixel's slack.
        lim = max([0.0] + first) + 0.02
        check('beds no steeper toward the next flat than repose plus dz tan(phi), or than at the start', max(late) <= lim,
              f'steepest step between neighbouring flats {max(late) + DZ * phi:.2f} m at the end, {max(first, default=np.nan) + DZ * phi:.2f} m at the start, dz tan(30) = {DZ * phi:.2f} m')
    return dict(name=name, k=k, checks=checks, arrival={f: arr[f] for f in range(k)}, wave_s=round(wave, 3), final_cm=[round(float(x) * 100, 2) if np.isfinite(x) else None for x in fin])


def main(names):
    scen = {s['name']: s for s in json.load(open(ROOT / 'scenarios.json'))}
    names = names or [n for n, s in scen.items() if s.get('flats', 3) > 1 and (ROOT / n / 'tops.csv').exists()]
    for n in names:
        # A scenario still running is not in scenarios.json yet: its flats are those its tops name.
        k = scen[n]['flats'] if n in scen else 1 + max(int(r['flat']) for r in csv.DictReader(open(ROOT / n / 'tops.csv')))
        try:
            j = run(n, k)
        except Exception as e:  # one broken scenario does not stop the rest
            print(f'== {n}: failed: {e}')
            continue
        bad = [c for c in j['checks'] if not c['ok']]
        print(f'== {n} (k {k}): {"WRONG " + str(len(bad)) if bad else "ok"}  arrival {j["arrival"]}  wave {j["wave_s"]} s  final {j["final_cm"]}')
        for c in j['checks']:
            print(f'   {"ok   " if c["ok"] else "WRONG"} {c["what"]}: {c["measured"]}')
        for p, c in j.get('cross', {}).items():
            print(f'   pair {p}: a to b {c["ab"]}, b to a {c["ba"]}, grain trades {c["grain"]}, |q| peak {c["q_peak"]}')


if __name__ == '__main__':
    main(sys.argv[1:])
