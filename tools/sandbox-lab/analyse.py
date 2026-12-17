"""Reduce real sandbox snapshots. A sample never treats a stored sleep velocity as movement."""
from read import DATA, DEST, S, cases, fingerprints, samples, materials
from collections import Counter, defaultdict
from statistics import median, mean
from math import atan, degrees, hypot, ceil
import json
import sys

M=materials()
pairs=cases(len(M)-1)
groups=range(ceil(len(pairs)/220))
byname={m['name']:i for i,m in enumerate(M) if m}
_,_,unit,fluids,dt=(DATA/'left.tsv').read_text().splitlines()[0].split('\t')
unit=float(unit)
fluid=[0]+json.loads(fluids)
salt=byname['salt']
salt_unit=M[salt]['kg']/2**24
water=byname['water']
volatile={byname[n] for n in ('water','coffee','purple sea','oil','crude','tar','liquid nitrogen')}
static={i for i,m in enumerate(M) if m and (m['family']=='Solid' or m['name']=='steam')}

def rnd(x):
    return round(x,7)

def centre(c):
    return [sum(p[k] for p in c)/len(c) for k in (0,1)] if c else [0,0]

def height(c):
    # Two-pixel bins match the liquid pressure lattice. A surface needs at least two adjacent columns.
    h=[0.]*8
    for p in c:
        j=min(7,int(p[0]/2))
        h[j]=max(h[j],p[1])
    return h

def angle(h):
    # Least-squares fit on each flank. Keep the more populated side when the pour starts off centre.
    i=h.index(max(h))
    a,b=h[:i+1],h[i:][::-1]
    side=[z for z in max([a,b],key=lambda q:sum(y>0 for y in q)) if z]
    if len(side)<3: return None
    axis=[2*j+1-len(side) for j in range(len(side))]
    return round(degrees(atan(sum(x*y for x,y in zip(axis,side))/sum(x*x for x in axis))),2)

def balance(c):
    kg=J=K=held=boiled=solute=0.
    for _,_,vx,vy,m,sleep,h,w,s,_ in c:
        mass=M[m]['kg']
        if m==salt: mass-=w*salt_unit
        elif m in volatile:
            mass-=w*unit
            boiled+=w*unit
        elif w and 0<w>>24<len(fluid):
            held+=M[fluid[w>>24]]['kg']*(w&0xffffff)/2**23
        solute+=s*salt_unit
        kg+=mass
        J+=M[m]['kg']*h  # Heat solver stores enthalpy per full parcel until retirement.
        if not sleep: K+=.5*mass*(vx*vx+vy*vy)
    return [kg+held+solute,J,K,held,boiled,solute]

def displ(c,d):
    # Symmetric nearest neighbour distance ignores arbitrary order of GPU compaction.
    a={(x,y) for x,y,*_ in c}
    b={(x,y) for x,y,*_ in d}
    if not a or not b: return None
    def residual(x,y):
        return max((min(hypot(i-u,j-v) for u,v in y) for i,j in x-y),default=0)
    return round(max(residual(a,b),residual(b,a)),5)

def sample(t,c):
    n=len(c)
    h=height(c)
    top=[z for z in h if z]
    return [t,n,round(sum(p[5] for p in c)/max(n,1),4),
            *map(rnd,balance(c)),round(max(top)-min(top),4) if top else None,
            round(mean(top),4) if top else None, *[round(x,4) for x in centre(c)]]

def profiles():
    entries=[]
    for line in (DATA/'profile.tsv').read_text().splitlines()[1:]:
        i,k,*xs=line.split('\t')
        if k=='case':
            p=dict(pair=list(map(int,xs)),phases=[],kernels=[])
            entries.append(p)
        elif k=='tick':
            ticks=sorted(json.loads(xs[0])[4:])
            p.update(median=round(median(ticks),3),p95=round(ticks[ceil(.95*len(ticks))-1],3))
        elif k!='air':
            p['kernels' if '.' in k else 'phases'].append([k,round(float(xs[0]),5),int(xs[1])])
    for p in entries:
        p['kernels']=sorted(p['kernels'],key=lambda q:-q[1])[:5]
    return entries

def snapshot(mode,t):
    for g in groups:
        for tick,cups in samples(mode,g):
            if t==tick:
                yield cups
                break
        else: raise ValueError((mode,t,g))

def mirror(out):
    shifted=[c for x in snapshot('shift',90) for c in x]
    for g,frames in enumerate(zip(*(snapshot(m,90) for m in ('down','up','base')))):
        for i,(a,b,base) in enumerate(zip(*frames)):
            j=g*220+i
            off=shifted[(j-21)%len(pairs)]
            # Gravity is unchanged when layers swap. Compare final horizontal position, never inverted y.
            out[j].update(layerDx=rnd(abs(centre(a)[0]-centre(b)[0])),layerDn=len(a)-len(b),
                translated=rnd(hypot(*(x-y for x,y in zip(centre(base),centre(off))))),
                shiftDn=len(base)-len(off))

def scan():
    result=[]
    for g in groups:
        rows=[dict(pair=p,series=[],replay=None,sleepDrift=0) for p in pairs[g*220:(g+1)*220]]
        for (t,cols),(t2,rep),(t3,rev) in zip(*(samples(mode,g) for mode in ('left','again','right'))):
            assert t==t2==t3
            fa,fb=fingerprints(cols),fingerprints(rep)
            for i,(r,c,b) in enumerate(zip(rows,cols,rev)):
                v=sample(t,c)
                r['series'].append(v)
                if fa[i]!=fb[i] and not r['replay']:r['replay']=t
                if t==1:
                    r['start']=Counter(p[4] for p in c)
                    r['hash']=fa[i]
                if t>=358:
                    if t>358:
                        d=displ(c,previous[i])
                        if d is not None:
                            r['jitter']=max(d,r.get('jitter',0))
                            if all(p[5] for p in c+previous[i]):r['sleepDrift']=max(r['sleepDrift'],d)
                    if t==360:
                        r['end']=Counter(p[4] for p in c)
                        r['endHash']=fa[i]
                        r['deltaMass']=rnd(v[3]-r['series'][0][3])
                        r['deltaHeat']=round(v[4]-r['series'][0][4],3)
                        r['wall']=sum(not (0<=p[0]<=16 and 0<=p[1]<=16) for p in c)
                        r['mirrorDn']=len(c)-len(b)
                        r['mirrorDx']=round(abs(centre(c)[0]+centre(b)[0]-16),4) if c and b else None
                        r['angle']=angle(height(c))
                        r['level']=[round(h,3) for h in height(c)]
                        r['creep']=round(abs(v[10]-r['series'][-5][10]),5) if v[10] and r['series'][-5][10] else None
                        tlast=max((p[0] for p in r['series'] if p[2]<1),default=0)
                        r['settle']=next((p[0] for p in r['series'] if p[0]>tlast and p[0]<=330),None)
            previous=cols
        result.extend(rows)
    mirror(result)
    return result

def cadence():
    modes=[f'{q}-{hz}' for q in ('low','high','ultra') for hz in (30,60,144)]
    mismatch={}
    for mode in modes:
        diff=Counter()
        hashes={}
        for g in groups:
            for tick,cups in samples(mode,g):
                hashes[g,tick]=fingerprints(cups)
        if mode==modes[0]: baseline=hashes
        assert hashes.keys()==baseline.keys()
        for (g,t),h in hashes.items():
            for i,(a,b) in enumerate(zip(h,baseline[g,t])):
                if a!=b:diff[g*220+i]+=1
        mismatch[mode]=list(diff)
    return mismatch

def ledger():
    groups_total=[]
    for row in (DATA/'ledger.tsv').read_text().splitlines():
        g,k,*v=row.split('\t')
        if k=='ledger' and v[0] in ('1','360'):
            if v[0]=='1': start=json.loads(v[1])
            else:
                air,phase,clamp,steam=[a-b for a,b in zip(json.loads(v[1]),start)]
                for t,cups in samples('ledger',int(g)):
                    if t in (1,360):
                        kg,j,*_=balance([p for c in cups for p in c])
                        if t==1: k0,j0=kg,j
                groups_total.append(dict(batch=int(g),kg=k0,J=j0,massError=kg-k0+steam,
                    heatError=j-j0+air+phase+clamp,air=air,phase=phase,clamp=clamp,vapour=steam))
    return groups_total

if __name__=='__main__':
    if 'reuse' in sys.argv:
        raw=json.loads((DATA/'matrix.json').read_text())
    else:
        raw=scan()
        (DATA/'matrix.json').write_text(json.dumps(raw))
    print(len(raw),'rows',flush=True)
    if 'scan' not in sys.argv:
        checks=cadence()
        result=dict(materials=M,rows=raw,ledger=ledger(),profiles=profiles(),cadence=checks)
        DEST.mkdir(parents=True,exist_ok=True)
        (DEST/'matrix.json').write_text(json.dumps(result,separators=(',',':'),allow_nan=False)+'\n')
