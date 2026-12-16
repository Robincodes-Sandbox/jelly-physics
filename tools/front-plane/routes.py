"""#467. Four-connected paths through the grid the GPU stepped, y up."""
from collections import deque
from functools import lru_cache

def cross(w,h,blocked,left,right,bottom,top):
    """Shortest path between two vertical segments, compressed to turns."""
    parent={}
    queue=deque()
    for y in range(bottom,top):
        start=y*w+left
        if not blocked[start]:
            queue.append(start)
            parent[start]=None
    while queue:
        i=queue.popleft()
        y,x=divmod(i,w)
        if x==right and bottom<=y<top:
            route=[]
            step=None
            while i is not None:
                prev=parent[i]
                if prev is None or prev-i!=step:
                    route.append([i%w,i//w])
                if prev is not None:
                    step=prev-i
                i=prev
            return route[::-1]
        for j in (i-1 if x else i,i+1 if x+1<w else i,i-w,i+w):
            if 0<=j<w*h and not blocked[j] and j not in parent:
                parent[j]=i
                queue.append(j)
    return []

@lru_cache(maxsize=1024)
def solve(w,h,runs,kind,side,d):
    assert (w,h)==(96*d,62*d)
    blocked=bytearray(w*h)
    end=0
    for a,b,bits in runs:
        assert end<=a<b<=w*h and 1<=bits<=7
        end=b
        # Plane 2 is half open. A full pressure stop or even one native
        # particle stop rules a cell out of our positive certificate.
        if bits&5:
            blocked[a:b]=bytes([1])*(b-a)
    x,y,z=(82,23,53) if kind=='flow' else (70,12,32)
    left=x*d//2-1
    right=w-1-left
    if side<0:
        left,right=right,left
    bottom=(y*d+1)//2
    top=z*d//2
    low=cross(w,top,blocked,left,right,bottom,top)
    path=low or cross(w,h,blocked,left,right,bottom,top)
    if not path and any(bits&4 and not bits&1 for a,b,bits in runs):
        raise ValueError('check single-pixel bottlenecks before declaring a dam')
    return dict(route=path,withinHead=bool(low))

def proof(grid,c,d):
    return solve(grid['w'],grid['h'],tuple(map(tuple,grid['runs'])),c['kind'],c['side'],d)

if __name__=='__main__':
    def check(rows):
        return cross(5,3,bytearray(int(s) for s in ''.join(rows)),0,4,0,2)
    assert not check(['00100']*3)
    assert not check(['01000','00100','00010'])
    assert check(['00010','01000','11111'])==[[0,0],[2,0],[2,1],[4,1]]
    assert check(['00100','00000','00100'])==[[0,1],[4,1]]
    assert check(['00100','00100','00000'])==[[0,1],[1,1],[1,2],[4,2],[4,1]]
    assert proof(dict(w=96,h=62,runs=[[i,i+1,2] for i in range(48,96*62,96)]),dict(kind='flow',side=-1),1)['route']==[[55,12],[40,12]]
    print('dam, diagonal, turns, single gap, overhead and half-depth checks passed')
