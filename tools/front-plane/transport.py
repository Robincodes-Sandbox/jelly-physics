"""Contrast vessel registration, a raised pulse and the Workshop scale."""
from pathlib import Path
import sys, tomllib, shutil
from review import root, read, write

sweep, plain, raised, workshop = map(Path,sys.argv[1:])
out=root/'transport'
out.mkdir(exist_ok=True)
mats={m['name']:m for m in tomllib.loads(Path('data/materials.toml').read_text())['material']}
base={r['key']:r for r in read(root/'results.json')}
cases={}
def measure(path):
    run=read(path)
    fs=run['frames']
    def gain(a):
        return max(x['past'] for x in a)-a[0]['past']
    for f in fs:
        before,inside,past=f['bandsAtGate']
        assert f['past']==past['n'] and f['inside']==inside['n']
        assert sum(f['count'].values())==before['n']+inside['n']+past['n']
    tail=fs[-1]['bandsAtGate']
    return dict(gain=gain(fs),open=gain(run['control']),
        visible=max(f['bandsAtGate'][2]['visible'] for f in fs),
        belowAlpha=sum(a['n']-a['visible'] for f in fs for a in f['bandsAtGate'][1:]),
        ends=[a['n'] for a in tail],over=tail[1]['over'],
        forward=round(sum(a['forward'] for a in tail)/sum(a['n'] for a in tail),4),
        past=[f['past'] for f in fs])
for k,r in base.items():
    c=r['c']
    if c['kind'] not in ('flow','through'):
        continue
    path=k+'.json'
    if not (sweep/path).exists():
        raise FileNotFoundError(path)
    test=measure(sweep/path)
    controls={}
    for kind,d in [('terrain',plain),('raised',raised),('workshop',workshop)]:
        if (d/path).exists():
            m=measure(d/path)
            m['maxDelta']=max(abs(i-j) for i,j in zip(m['past'],test['past'],strict=True))
            controls[kind]=m
    mat=mats[c['m']]
    props={f:mat[f] for f in ['family','cohesion_pa','friction_angle_deg','viscosity_pa_s','viscosity_sheared_pa_s'] if f in mat}
    if props['family']=='granular':
        cause='cohesion and friction' if props.get('cohesion_pa') else 'friction'
    elif 'viscosity_sheared_pa_s' in props:
        cause='rate-dependent viscosity'
    else:
        cause='viscous contact'
    if 467 in r['issues']:
        assert 'raised' in controls and 'workshop' in controls
        assert 'terrain' in controls or c['kind']=='through'
    cases[k]=dict(material=c['m'],original=467 in r['issues'],test=test,props=props,
                  contact=cause,**controls)
flagged={k:t for k,t in cases.items() if t['original']}
def total(k):
    rows=[v for v in cases.values() if k in v]
    return len(rows),max(x[k]['maxDelta'] for x in rows)
print('terrain n, max difference',total('terrain'))
print('baseline flags',len(flagged),'unseen',sum(v['test']['belowAlpha'] for v in flagged.values()))
print('raised failures',[k for k,v in flagged.items() if v['raised']['gain']<v['raised']['open']*.25])
print('workshop failures',sum(v['workshop']['gain']<v['workshop']['open']*.25 for v in flagged.values()))
print('missing exit',[k for k,v in cases.items() if v['test']['gain'] and not v['test']['visible']])
print('water',[(k,v['test']['gain'],v['test']['open']) for k,v in cases.items() if v['material']=='water'])
write(out/'pulses.json',cases)
for name,path in [('terrain',plain),('clear',raised),('workshop',workshop)]:
    for d in [1,2]:
        f='ticks-'+str(d)+'.json.gz'
        shutil.copyfile(path/f,out/(name+'-'+f))
for key in ('flow-14-vessel--1-1','flow-09-vessel-1-1','flow-02-vessel-1-1','through-03-runner-1-1','through-02-chamber-1-2'):
    for name,path in [('contact',sweep),('clear',raised),('workshop',workshop)]:
        file=key+'-15.png'
        shutil.copyfile(path/file,out/(name+'-'+file))
