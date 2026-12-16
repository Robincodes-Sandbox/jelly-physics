"""Read existing unforced 20 s experiments and any independent repeat folder."""
from pathlib import Path
import sys
from review import root,read,write,save_gzip

def evaluate(label,run):
    a=run['frames']
    assert [r['t'] for r in a]==list(range(0,1201,5))
    assert all(f['count']==a[0]['count'] and not f['bursts'] for f in a)
    assert not run['c'].get('side')
    start=a[0]
    late=[r for r in a if r['t']>=300]
    initial=late[0]
    def cube(f,k):
        return (f.get('cube') or {}).get(k,0.)
    def partial(f):
        # Sensitivity only. Retain all mesh kinetic energy, including
        # flex. Charge only the displaced slice of the lifting work.
        return f['energy']-.5*cube(f,'U')
    def percent(fn):
        return max(100*(fn(f)-fn(initial))/fn(start) for f in late)
    crest=max(late,key=lambda f:f['energy'])
    trough=min(late,key=lambda f:f['K'])
    after=max([r for r in late if r['t']>=trough['t']],key=lambda f:f['K'])
    def difference(f):
        return {k:round(v,5) for k,v in dict(
            fluidK=f['K']-initial['K'],fluidU=f['U']-initial['U'],
            cubeK=cube(f,'K')-cube(initial,'K'),cubeU=cube(f,'U')-cube(initial,'U'),
            full=f['energy']-initial['energy'],slice=partial(f)-partial(initial)).items()}
    return dict(label=label,key=run['c']['key'],sha=run['sha'],raw=percent(lambda f:f['energy']),
        coupled=percent(partial),peakTick=crest['t'],atPeak=difference(crest),end=difference(late[-1]),
        fluidK=[initial['K'],trough['K'],after['K'],late[-1]['K']],minTick=trough['t'],
        reboundTick=after['t'],endPercent=100*(partial(late[-1])-partial(initial))/partial(start),
        minFloor=min((cube(f,'bottom')-4 for f in late if f['cube']),default=None),
        samples=[[r['t'],r['energy'],partial(r),r['K'],r['U'],cube(r,'K'),cube(r,'U')] for r in late])

base=[r for r in read(root/'lakes.json') if r.get('extended') and not r['c'].get('side')]
assert len(base)==10
rows=[evaluate('Original',r) for r in base]+[evaluate('Repeat',read(root/'oil-repeat.json'))]
out=root/'energy'
out.mkdir(exist_ok=True)
if len(sys.argv)>1:
    p=Path(sys.argv[1])
    runs=[read(p/(k['key']+'.json')) for k in read(p/'verdicts.json')['result']]
    assert runs and all(r['d']==1 for r in runs)
    save_gzip(out/'repeat.json.gz',runs)
    rows.extend(evaluate('Follow-up',r) for r in runs)
write(out/'recovery.json',rows)
for x in rows:
    if x['raw']>1 or x['coupled']>1 or x['fluidK'][-1]>1:
        print(x['label'],x['key'],round(x['raw'],3),round(x['coupled'],3),round(x['endPercent'],3),x['fluidK'])
