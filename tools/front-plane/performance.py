"""Report paired results after all three independent #470 passes finish."""
from pathlib import Path
import sys
from collections import Counter
from statistics import median
from review import root, read, write, save_gzip

src=Path(sys.argv[1])
out=root/'timing'
out.mkdir(exist_ok=True)
pairs=read(src/'pairs.json')
assert pairs.keys()==read(root/'issue-470.json').keys()
assert all(len(t)==3 for t in pairs.values())
samples=read(src/'machine.json')
write(out/'machine.json',samples)
cases={}
for index in range(3):
    trial=src/str(index)
    checks=read(trial/'verdicts.json')
    assert checks['runs']==298 and checks['groups']['safety']==[0,298] and len(checks['hashes'])==1
    details={}
    for result in checks['result']:
        k=result['key']
        cases[k]=result['c']
        frames=read(trial/(k+'.json'))
        details[k]={p:[f['ms'] for f in frames[p]] for p in ['frames','control']}
    save_gzip(out/('trial-'+str(index+1)+'.json.gz'),details)
rows={}
for key,trials in read(src/'survivors.json').items():
    assert pairs[key]==trials and sum(t[0]>1.2*t[1] for t in trials)>=2
    rows[key]=dict(kind=cases[key]['kind'],material=cases[key]['m'],d=int(key[-1]),trials=trials,
        delta=round(median(a-b for a,b,_ in trials),3),ratio=median(t[2] for t in trials),
        hits=sum(a>1.2*b for a,b,_ in trials))
rows=dict(sorted(rows.items(),key=lambda kv:-kv[1]['delta']))
summary=dict(selected=len(pairs),survived=len(rows),allThree=sum(t['hits']==3 for t in rows.values()),
             byKind=Counter(r['kind'] for r in rows.values()),byDensity=Counter(r['d'] for r in rows.values()),
             subMillisecond=sum(r['delta']<1 for r in rows.values()),
             sha=checks['hashes'][0],method='Each trial uses the original frame medians. Exceed 120% of the paired open control in at least two of three isolated runs. Dispatch to queue completion includes the extra work of the actor or boundary. This is not a shader-only time.')
write(out/'survivors.json',rows)
write(out/'measurement.json',summary)
print(summary)
