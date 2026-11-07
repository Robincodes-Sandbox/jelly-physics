#!/usr/bin/env python3
"""The ejecta measurement (crates/play/examples/ejecta.rs) as one line per weapon, target and channel across the
scales: the median and p95 launch speed in m/s, the p95 vacuum apex in pixels, and the median over sqrt(g R).
usage: tools/ejecta-table.py docs/plans/ejecta/before-summary.csv [after-summary.csv]"""
import csv, sys

def load(p):
    out = {}
    for r in csv.DictReader(open(p)):
        if r['channel'] != 'none':
            out[(r['weapon'], r['target'], r['channel'], r['scale'])] = r
    return out

def f(x, d=1):
    try:
        return f"{float(x):.{d}f}"
    except ValueError:
        return "-"

def table(rows, title):
    seen = list(dict.fromkeys(k[:3] for k in rows))
    weapons = list(dict.fromkeys(k[0] for k in seen))
    targets = list(dict.fromkeys(k[1] for k in seen))
    keys = sorted(seen, key=lambda k: (weapons.index(k[0]), targets.index(k[1]), k[2]))
    print(f"\n{title}\n")
    print("| weapon | target | channel | v med m/s x1 / x2.5 / x10 | v p95 m/s | apex p95 px | v/sqrt(gR) med | R px |")
    print("|---|---|---|---|---|---|---|---|")
    for w, t, ch in keys:
        cells = [rows.get((w, t, ch, s)) for s in ("1", "2.5", "10")]
        col = lambda name, d=1: " / ".join(f(c[name], d) if c else "-" for c in cells)
        print(f"| {w} | {t} | {ch} | {col('v_med_m_s', 2)} | {col('v_p95_m_s', 1)} | {col('apex_p95_px', 0)} | {col('vgr_med', 2)} | {col('crater_r_px', 1)} |")

for p in sys.argv[1:]:
    table(load(p), p)
