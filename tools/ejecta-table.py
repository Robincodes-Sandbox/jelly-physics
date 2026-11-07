#!/usr/bin/env python3
"""The ejecta measurement (crates/play/examples/ejecta.rs) as one line per weapon, target and channel across the
scales: the median and p95 launch speed in m/s, the p95 vacuum apex in pixels, and the median over sqrt(g R).
With two files, one line per weapon, target and channel, before then after: the median speed, the p95 apex the
overlay's drag lets a drawn piece reach (vacuum for the solver's matter), and the median and p95 over sqrt(g R).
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

def compare(before, after):
    keys = list(dict.fromkeys(k[:3] for k in list(before) + list(after)))
    print("| weapon | target | channel | | v med m/s x1 / x2.5 / x10 | apex p95 px (drag) | v/sqrt(gR) med | v/sqrt(gR) p95 | R px |")
    print("|---|---|---|---|---|---|---|---|---|")
    for w, t, ch in keys:
        for tag, rows in (("before", before), ("after", after)):
            cells = [rows.get((w, t, ch, s)) for s in ("1", "2.5", "10")]
            col = lambda name, d=1: " / ".join(f(c[name], d) if c else "-" for c in cells)
            lead = f"| {w} | {t} | {ch} |" if tag == "before" else "| | | |"
            print(f"{lead} {tag} | {col('v_med_m_s', 2)} | {col('apex_drag_p95_px', 0)} | {col('vgr_med', 2)} | {col('vgr_p95', 2)} | {col('crater_r_px', 1)} |")

if len(sys.argv) == 3:
    compare(load(sys.argv[1]), load(sys.argv[2]))
else:
    for p in sys.argv[1:]:
        table(load(p), p)
