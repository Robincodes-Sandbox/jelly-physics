#!/usr/bin/env python3
"""The numbers behind public/inspect/<scenario>/: per scenario, what each material's count, centre of mass, speeds and
sleep did over the run, and the flags worth a look (mass lost or gained with no pour, matter outside its box, speeds
that never decay, levels out of line). python3 tools/inspect-analyse.py [scenario ...]"""
import csv, json, sys
from collections import defaultdict
from pathlib import Path

ROOT = Path('public/inspect')
# A back flat's particle is four of the front's (ADR 0050, the crossing's units).
WEIGHT = [1, 4, 4, 4, 4]


def load(name):
    rows = list(csv.DictReader(open(ROOT / name / 'series.csv')))
    for r in rows:
        for k in r:
            if k not in ('material',):
                r[k] = float(r[k])
    return rows


def main(names):
    scen = {s['name']: s for s in json.load(open(ROOT / 'scenarios.json'))} if (ROOT / 'scenarios.json').exists() else {}
    names = names or sorted(p.name for p in ROOT.iterdir() if (p / 'series.csv').exists())
    for n in names:
        rows = load(n)
        ts = sorted({r['t'] for r in rows})
        by = defaultdict(dict)  # (flat, material) -> t -> row
        for r in rows:
            by[(int(r['flat']), r['material'])][r['t']] = r
        print(f'== {n}: {scen.get(n, {}).get("title", "")}')
        mats = sorted({m for _, m in by})
        flats = sorted({f for f, _ in by})
        for m in mats:
            # Mass in front particles: a back flat's particle is WEIGHT of the front's (ADR 0050, the crossing's units).
            tot = {t: sum(WEIGHT[f] * by[(f, m)].get(t, {}).get('count', 0) for f in flats) for t in ts}
            line = '  '.join(f'{t:g}:{int(tot[t])}' for t in ts if t == int(t))
            print(f'  {m:7s} mass   {line}')
            for f in flats:
                d = by.get((f, m))
                if not d:
                    continue
                first, last = d[min(d)], d[max(d)]
                out = max(r['outside'] for r in d.values())
                peak = max(d.values(), key=lambda r: r['max_v'])
                late = [r for t, r in d.items() if t >= ts[-1] - 2]
                late_mean = sum(r['mean_v'] for r in late) / len(late)
                print(f'    f{f} n {int(first["count"])}->{int(last["count"])}  com y {first["com_y_px"]:.1f}->{last["com_y_px"]:.1f} x {first["com_x_px"]:.1f}->{last["com_x_px"]:.1f}'
                      f'  top {first["top_px"]:.0f}->{last["top_px"]:.0f}  vmax {peak["max_v"]:.2f}@{peak["t"]:g}  mean_v last2s {late_mean:.3f}'
                      f'  p99 last {last["p99_v"]:.3f}  asleep {last["asleep"]:.2f}  outside max {int(out)}')
        run = list(csv.DictReader(open(ROOT / n / 'run.csv')))
        sub = max(int(r['substeps']) for r in run)
        print(f'  run: particles {run[0]["particles"]}->{run[-1]["particles"]}  substeps max {sub}  asleep regions end {run[-1]["asleep_regions"]}')


if __name__ == '__main__':
    main(sys.argv[1:])
