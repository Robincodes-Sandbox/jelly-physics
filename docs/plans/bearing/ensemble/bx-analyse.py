# Eleventh pass: the plate measures from `jp cases ... --print` outputs. usage: bx-analyse.py file...
import math, re, sys
CASES = {'bearing/plate': (('y', 'span', 2.3), ('speed', 'mean', 4.0)), 'bearing/plate-x10': (('y', 'span', 7.0), ('speed', 'mean', 14.0))}
def parse(path):
    out = {}; cur = None; hdr = None
    for l in open(path):
        l = l.rstrip('\n')
        m = re.match(r'^([a-z][a-z0-9/-]+?)(/gpu)? +(PASS|WRONG)', l)
        if m: cur = m.group(1); out[cur] = []; hdr = None; continue
        if cur and l.startswith('t_s\t'): hdr = l.split('\t'); out[cur] = (hdr, []); continue
        if cur and hdr and re.match(r'^[0-9.]+\t', l):
            out[cur][1].append([float(x) if x not in ('', 'nan', 'NaN', 'inf', '-inf') else math.nan for x in l.split('\t')])
    res = {}
    for cid, ms in CASES.items():
        if cid not in out or not out[cid]: continue
        hdr, rows = out[cid]
        for s, red, fr in ms:
            i = hdr.index(s)
            v = [r[i] for r in rows if r[0] >= fr - 1e-9 and not math.isnan(r[i])]
            if not v: continue
            res[(cid, s)] = (max(v) - min(v)) if red == 'span' else sum(v) / len(v)
    return res
print('file | x1 speed mm/s | x1 y span px | x10 speed mm/s | x10 y span px')
for p in sys.argv[1:]:
    r = parse(p)
    g = lambda k, f: f(r[k]) if k in r else '-'
    print(f"{p.split('/')[-1]} | {g(('bearing/plate','speed'), lambda x: f'{1000*x:.2f}')} | {g(('bearing/plate','y'), lambda x: f'{x:.2f}')} | {g(('bearing/plate-x10','speed'), lambda x: f'{1000*x:.3f}')} | {g(('bearing/plate-x10','y'), lambda x: f'{x:.3f}')}")
