"""W3. Width of the widest face-connected corridor in the incoming band."""
from functools import lru_cache

def fits(rows, width, side):
    """Can a side x side square translate through this binary image?"""
    if side > min(width,len(rows)):
        return False
    # Each bit anchors a square at its lower left. Intersect every row
    # and column it would cover, then flood the remaining anchors.
    anchors=[]
    for y in range(len(rows)-side+1):
        cols=rows[y]
        for j in range(y+1,y+side):
            cols &= rows[j]
        mask=cols
        for j in range(1,side):
            mask &= cols >> j
        anchors.append(mask)
    seen=[a&1 for a in anchors]
    pending=[i for i,v in enumerate(seen) if v]
    target=1<<(width-side)
    while pending:
        y=pending.pop()
        bits=seen[y]
        while True:
            more=(bits | (bits<<1) | (bits>>1)) & anchors[y]
            if more==bits:
                break
            bits=more
        if bits&target:
            return True
        seen[y]=bits
        for j in [y-1,y+1]:
            if 0<=j<len(anchors):
                add=bits & anchors[j] & ~seen[j]
                if add:
                    seen[j] |= add
                    pending.append(j)
    return False

@lru_cache(maxsize=2048)
def compute(w,runs,vessel,d):
    # Anchor in the two source strips, reflected across x=96.
    x,bottom,top=(60,23,53) if vessel else (40,12,32)
    left=x*d
    width=(192-2*x)*d
    top*=d
    bottom*=d
    rows=[(1<<width)-1]*(top-bottom)
    assert w==96*d
    for start,end,bits in runs:
        if not bits&5:
            continue
        for y in range(max(bottom//2,start//w),min((top+1)//2,(end-1)//w+1)):
            a=max(0,2*(start-y*w)-left)
            b=min(width,2*(end-y*w)-left)
            if a>=b:
                continue
            mask=~(((1<<(b-a))-1)<<a)
            for j in (2*y,2*y+1):
                if bottom<=j<top:
                    rows[j-bottom]&=mask
    lo,hi=0,min(width,len(rows))+1
    while hi-lo>1:
        mid=(lo+hi)//2
        if fits(rows,width,mid):
            lo=mid
        else:
            hi=mid
    return lo

def clearance(grid,vessel,d):
    return compute(grid['w'],tuple(map(tuple,grid['runs'])),vessel,d)

if __name__=='__main__':
    # A dam, a four-pixel slot, a diagonal leak and a bent corridor.
    assert not fits([0b11011]*5,5,1)
    slot=[0b1110111]+[127]*4+[0b1110111]
    assert fits(slot,7,4) and not fits(slot,7,5)
    assert not fits([0b001,0b010,0b100],3,1)
    rows=[0b0001111]*2+[0b0001100]*2+[0b1111100]*2
    assert fits(rows,7,2) and not fits(rows,7,3)
    for d in (1,2):
        w=96*d
        wall=[[y*w+w//2,y*w+w//2+1,5] for y in range(17*d)]
        assert compute(w,tuple(map(tuple,wall)),True,d)==19*d
        assert compute(w,(),False,d)==20*d
    print('Clearance checks passed')
