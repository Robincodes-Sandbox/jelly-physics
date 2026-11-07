"""Expected values for data/cases/33-shapes.toml (ADR 0106), rebuilt apart from the Rust: the masks, a brute-force
Euclidean distance transform, and the row-serpentine diffusion of particle counts. Run: python3 tools/shapes-expect.py"""
import math
S=0.015; S3=S**3
def circle(cx,cy,r):
    px=set()
    for y in range(int(math.floor(cy-r))-1,int(math.ceil(cy+r))+1):
        for x in range(int(math.floor(cx-r))-1,int(math.ceil(cx+r))+1):
            if (x+.5-cx)**2+(y+.5-cy)**2<=r*r: px.add((x,y))
    return px
def rect(x0,y0,x1,y1): return {(x,y) for x in range(x0,x1) for y in range(y0,y1)}
def edt2(px):
    # exact by growing search radius over outside pixels
    d={}
    for (x,y) in px:
        r=1; best=None
        while True:
            for dx in range(-r,r+1):
                for dy in range(-r,r+1):
                    if max(abs(dx),abs(dy))!=r: continue
                    if (x+dx,y+dy) not in px:
                        v=math.hypot(dx,dy)
                        if best is None or v<best: best=v
            if best is not None and best<=r: break
            r+=1
        d[(x,y)]=best
    return d
def depth(px):
    d=edt2(px); m=max(d.values())
    return {k:((v-1)/(m-1) if m>1 else 0) for k,v in d.items()}, m
def plan(px, rho_row, rho_dense, cc, ce):
    u,_=depth(px)
    x0=min(p[0] for p in px); y0=min(p[1] for p in px); x1=max(p[0] for p in px)+1; y1=max(p[1] for p in px)+1
    owed=0.5; n={}; target=0
    for j,y in enumerate(range(y0,y1)):
        xs=range(x0,x1) if j%2==0 else range(x1-1,x0-1,-1)
        for x in xs:
            if (x,y) not in px: continue
            f=ce+(cc-ce)*u[(x,y)]; f=min(max(f,0),1)
            rho=rho_row+f*(rho_dense-rho_row)
            target+=rho*S3; owed+=rho/rho_row; k=math.floor(owed); owed-=k; n[(x,y)]=(k,rho)
    return n,target,u
print("== circle snow r25 at (60,40)")
for f in (0.5,1.0):
    c=circle(60,40,25); n,t,u=plan(c,210,830,f,f)
    N=sum(k for k,_ in n.values()); m=210*S3
    print(f"f={f} px={len(c)} N={N} mass={N*m:.6f} target={t:.6f} halfp={m/2:.6f} rho={210+f*620}")
c=circle(60,40,25); n,t,u=plan(c,1600,1700,1,1); N=sum(k for k,_ in n.values()); print("sand f=1 N",N,"mass",N*1600*S3,"target",t, "half",1600*S3/2)
print("== gradient rect 160x40 snow c1 e0, band x40..120, rows from its bottom (it sits 10 px up)")
r=rect(0,0,160,40); u,m=depth(r); print("dmax",m)
for (b0,b1) in ((0,4),(8,12),(16,24),(28,32),(36,40)):
    vals=[210+620*u[(x,y)] for x in range(40,120) for y in range(b0,b1)]
    print(b0,b1, round(sum(vals)/len(vals),3), "tol", round(210/80,3))
print("== temp rect 160x40 gravel c400 e0")
mS=1600*S3
tot=sum(1800*S3*840.0*((0+400*u[p])-20) for p in r)
print("heat_j",tot)
for (b0,b1) in ((0,4),(8,12),(16,24),(28,32),(36,40)):
    vals=[400*u[(x,y)] for x in range(40,120) for y in range(b0,b1)]
    print("T",b0,b1, round(sum(vals)/len(vals),3))
print("== hang sand circle r20 at (60,60), cut [55,50,65,54]")
c=circle(60,60,20)
fall=[(x,y) for (x,y) in c if 55<=x<65 and y>=54]
cut=[(x,y) for (x,y) in c if 55<=x<65 and 50<=y<54]
print("px",len(c),"fall",len(fall),"cut",len(cut),"mass fall",len(fall)*mS, "held after", len(c)-len(fall)-len(cut))
