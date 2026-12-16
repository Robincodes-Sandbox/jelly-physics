"""Rank the 99 distinct flagged cases in the 2b754dd1 measurement."""
from collections import Counter
import hashlib
from pathlib import Path
import subprocess
import sys
from review import read, write, root

source = Path(sys.argv[1])
commit = sys.argv[2] if len(sys.argv)>2 else '2b754dd1'
assert commit in ('2b754dd1','ad107f4f')
current = commit=='ad107f4f'
out = root/'non-timing'
out.mkdir(exist_ok=True)
v = read(source/'verdicts.json')
shader = subprocess.check_output(['git','show',commit+':public/viewer/gpu/jp_webgpu_bg.wasm'])
assert v['hashes']==[hashlib.sha256(shader).hexdigest()]
assert v['runs']==1260 and not v['missing']
materials = read(root/'grains/after.json')['cases']
paths = read(root/'paths/cases.json')
groups,scenes,combinations = Counter(),Counter(),Counter()
gaps,slow = Counter(),Counter()
rows = []
for r in v['result']:
    tests = {k:d for k,d in r['tests'].items() if k!='performance' and d}
    if not tests:
        continue
    key = r['key']
    c = r['c']
    groups.update(tests.keys())
    scenes[c['kind']]+=1
    combinations[' + '.join(sorted(tests))]+=1
    why = []
    if 'motion' in tests:
        assert tests['motion'][0][0]=='missing under flanks'
        frames = read(source/(key+'.json'))['frames']
        kinds = Counter()
        for f in frames:
            kinds.update(f['gaps'])
        assert sum(kinds.values())==sum(f['missing'] for f in frames)
        assert max(f['missing'] for f in frames)==r['stats']['missing']
        main = kinds.most_common(1)[0][0]
        gaps[main]+=1
        peak = max(frames,key=lambda f:f['missing'])
        label = {'translucent':'partial opacity','open':'an open surface dip',
                 'detached':'a sheet with air below','enclosed':'a gap bounded above and below'}[main]
        why.append(f"Most missing samples show {label}. Peak of {peak['missing']} at sample {peak['t']}.")
    if 'flux' in tests:
        s = r['stats']
        assert c['shape']=='vessel' and s['gain']<0.25*s['open']
        earlier = paths[key]['before']
        assert earlier['opened']==earlier['n']
        group = materials[key]['group'] if key in materials else c['m']
        slow[group]+=1
        why.append(f"Downstream gain {s['gain']} vs {s['open']} in the open control.")
    if 'residence' in tests:
        assert 'flux' in tests and r['stats']['exit'] is None
        why.append('No new downstream arrival in 36 samples.')
    if 'mass' in tests:
        if c['m']=='steam':
            assert tests['mass'][0][-1]=='source blocked'
            why.append('The LOW ring blocked the steam source.')
        elif c['m']=='thermite':
            why.append('Rock fell and lava rose in the inventory. The stock check has no conversion term for this reaction.')
        else:
            why.append('The independent stock check counts consumed reactant as missing.')
    if 'phase' in tests:
        a,b,p,q = tests['phase'][0]
        if c['m']=='steam':
            why.append('Steam onset was absent with the ring.')
        elif c['m']=='lava':
            why.append(f'The first water contact reaction appeared at tick {a} vs {b} in the control.')
        else:
            assert '8' in p.split(',') and '8' not in q.split(',')
            why.append('The damaged ring added gravel to the product set.'+
                       (' Only the ring run registered an onset.' if b is None else ''))
    if 'colour' in tests:
        assert key=='bank-30-ring-2'
        why.append('The two sampled patches contain different proportions of beans and sauce.')
    assert why
    rows.append(dict(key=key,scenario=c['kind'],material=c['m'],quality=r['d'],tests=tests,reason=' '.join(why)))

assert len(rows)==99 and sum(groups.values())==129
assert all(v['groups'][k][0]==n for k,n in groups.items())
assert slow=={'cohesive':35,'viscous':4,'oobleck':4}
if not current:
    assert gaps=={'enclosed':24,'open':10,'translucent':11,'detached':9}
print(groups,scenes,combinations,gaps,slow)
write(out/('current.json' if current else 'cases.json'),dict(commit=commit,hash=v['hashes'][0],cases=len(rows),
      hits=sum(groups.values()),rules=dict(groups.most_common()),scenarios=dict(scenes.most_common()),
      overlap=dict(combinations.most_common()),mainGap=dict(gaps.most_common()),
      lowFlux=dict(slow),rows=sorted(rows,key=lambda r:r['key'])))
