import tomllib, glob, re, math, sys, statistics as st
R='/Users/robin/Projects/pixel-game-4-bearing/data/cases/'
cases={}
for f in ['21-flats-hose.toml','28-dense-foam.toml','3-granular.toml','33-bearing.toml']:
    d=tomllib.load(open(R+f,'rb'))
    for c in d['case']: cases[c['id']]=c
def red(e,t,v,secs):
    fr=e.get('from',0.0); to=e.get('to',secs)
    w=[(a,b) for a,b in zip(t,v) if fr-1e-9<=a<=to+1e-9]
    if e['reduce']=='last': return w[-1][1] if w else math.nan
    w=[p for p in w if not math.isnan(p[1])]
    if not w: return math.nan
    x=[p[1] for p in w]
    r=e['reduce']
    return {'max':max(x),'min':min(x),'mean':sum(x)/len(x),'span':max(x)-min(x),'first':x[0]}.get(r, math.nan)
def parse(path):
    out={}; cur=None; hdr=None
    for l in open(path):
        l=l.rstrip('\n')
        m=re.match(r'^([a-z][a-z0-9/-]+?)(/gpu)? +(PASS|WRONG)',l)
        if m: cur=m.group(1); out[cur]={'v':m.group(3),'rows':[]}; hdr=None; continue
        if cur and l.startswith('t_s\t'): hdr=l.split('\t'); continue
        if cur and hdr and re.match(r'^[0-9.]+\t',l):
            out[cur]['rows'].append([float(x) if x not in ('','nan','NaN','inf','-inf') else math.nan for x in l.split('\t')])
    res={}
    for cid,o in out.items():
        c=cases.get(cid)
        if not c or not o['rows']: continue
        h=hdr_of(path,cid)
        t=[r[0] for r in o['rows']]
        for e in c.get('expect',[]):
            if e['series'] not in h: continue
            i=h.index(e['series'])
            v=[r[i] if i<len(r) else math.nan for r in o['rows']]
            res[(cid,e['series']+' '+e['reduce'])]=(red(e,t,v,c['seconds']),e['range'])
        res[(cid,'verdict')]=o['v']
    return res
_h={}
def hdr_of(path,cid):
    cur=None
    for l in open(path):
        m=re.match(r'^([a-z][a-z0-9/-]+?)(/gpu)? +(PASS|WRONG)',l)
        if m: cur=m.group(1); continue
        if cur==cid and l.startswith('t_s\t'): return l.rstrip('\n').split('\t')
    return []
allr={}
for e in ('true','false'):
    for k in range(5):
        p=f'/tmp/ens/e{e}-a{k}.txt'
        try: allr[(e,k)]=parse(p)
        except FileNotFoundError: pass
keys=sorted({k for r in allr.values() for k in r if k[1]!='verdict'})
print('case | measure | band | early off: mean, min..max | early on: mean, min..max | verdicts off/on | flip?')
for key in keys:
    row=[]
    rng=None
    for e in ('false','true'):
        vals=[allr[(e,k)][key][0] for k in range(5) if (e,k) in allr and key in allr[(e,k)]]
        rng=[allr[(e,k)][key][1] for k in range(5) if (e,k) in allr and key in allr[(e,k)]][:1] or rng
        row.append(vals)
    lo,hi=(rng[0] if rng else [None,None])
    def s(v):
        v=[x for x in v if not math.isnan(x)]
        return f'{st.mean(v):.4g}, {min(v):.4g}..{max(v):.4g} (n {len(v)})' if v else 'n/a'
    def inb(v): return sum(1 for x in v if lo<=x<=hi)
    a=[x for x in row[0] if not math.isnan(x)]; b=[x for x in row[1] if not math.isnan(x)]
    flip = (a and b and (max(a)<min(b) or max(b)<min(a)))
    print(f'{key[0]} | {key[1]} | {lo}..{hi} | {s(row[0])} in band {inb(row[0])}/{len(row[0])} | {s(row[1])} in band {inb(row[1])}/{len(row[1])} | {"separate" if flip else "overlap"}')
for cid in sorted({k[0] for r in allr.values() for k in r}):
    print(cid, 'off', [allr[("false",k)].get((cid,'verdict'),'-') for k in range(5) if ("false",k) in allr], 'on', [allr[("true",k)].get((cid,'verdict'),'-') for k in range(5) if ("true",k) in allr])
