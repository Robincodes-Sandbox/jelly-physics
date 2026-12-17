"""Decode the Live sampler ABI. Canonical particle order ignores unordered GPU compaction."""
from pathlib import Path
import struct, collections, json, math, hashlib

DATA = Path("target/sandbox-lab")
DEST = Path("docs/receipts/GAME-5/sandbox")
PART = struct.Struct("<4f16xIfII")
HEAT = struct.Struct("<fIIi")
S = .0375

def samples(mode, group):
    with (DATA / f"{mode}-{group}.bin").open("rb") as raw:
        while True:
            head = raw.read(8)
            if not head:
                return
            tick,n = struct.unpack("<II",head)
            p=raw.read(PART.size*n)
            h=raw.read(HEAT.size*n)
            assert len(p)==PART.size*n and len(h)==HEAT.size*n
            chambers=[[] for _ in range(220)]
            for i, ((x,y,vx,vy,tag,density,bean,shape), (heat,word,salt,queue)) in enumerate(zip(PART.iter_unpack(p),HEAT.iter_unpack(h))):
                x=(x/S-4)
                y=(y/S-4)
                cx,cy=int(x//20),int(y//20)
                assert 0<=cx<20 and 0<=cy<11, (mode,group,tick,x,y)
                raw_state=p[i*48:i*48+48]+h[i*16:i*16+16]
                chambers[cx+cy*20].append((x%20,y%20,vx,vy,tag&65535,tag>>31,heat,word,salt,raw_state))
            yield tick,chambers

def fingerprints(ls):
    return [hashlib.sha256(b''.join(sorted(p[-1] for p in cup))).hexdigest()[:16] for cup in ls]

def materials():
    m=[None]
    for row in (DATA/'materials.tsv').read_text().splitlines():
        key,name,fam,kg,h,angle,c,mu=row.split('\t')
        assert int(key)==len(m)
        m.append(dict(name=name,family=fam,kg=float(kg),h=float(h),angle=float(angle),cohesion=float(c),mu=float(mu)))
    return m

def cases(n):
    return [(a,a+d) for d in range(n) for a in range(1,n-d+1)]

if __name__=='__main__':
    for g in range(7):
        for (t,X),(r,Y) in zip(samples('left',g),samples('again',g)):
            dif=[i for i,(x,y) in enumerate(zip(fingerprints(X),fingerprints(Y))) if x!=y]
            if dif:print(g,t,len(dif),dif[:7])
