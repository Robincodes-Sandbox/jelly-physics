"""W3 dry transport check, with the original gate, directions and durations."""
from pathlib import Path
import shutil, sys, tomllib
from clearance import clearance
from review import read, root, save_gzip, write

catalogue={m['name']:m for m in tomllib.loads(Path('data/materials.toml').read_text())['material']}
original=read(root/'paths/cases.json')
out=root/'grains'
out.mkdir(exist_ok=True)

def measure(src,control):
    source=read(src/'verdicts.json')
    lifted=read(control/'verdicts.json')
    assert source['hashes']==lifted['hashes'] and len(source['hashes'])==1
    assert source['runs']==lifted['runs']==96 and not source['missing'] and not lifted['missing']
    raised={r['key']:r for r in lifted['result']}
    result={}
    raw={}
    for row in source['result']:
        k=row['key']
        v=original[k]
        grain=v['group']=='granular'
        assert grain or v['group']=='viscous'
        run=read(src/(k+'.json'))
        up=read(control/(k+'.json'))
        c=run['c']
        assert up['c']==dict(c,contrast='clear') and run['sha']==up['sha']==source['hashes'][0]
        fs=run['frames']
        d=run['d']
        assert fs[0]['count']==up['frames'][0]['count']
        assert len(fs)==len(up['frames'])==(36 if c['kind']=='flow' else 60)
        wet=any(f['held'] or len(f['count'])!=1 for f in fs)
        assert all(not row['tests'][name] for name in ['mass','safety','density']),k
        widths=[clearance(f['grid'],c['shape']=='vessel',d) for f in fs]
        def flux(frames):
            series=[x['past'] for x in frames]
            return max(series)-series[0]
        a=flux(fs)
        b=flux(up['frames'])
        assert a==row['stats']['gain'] and b==raised[k]['stats']['gain'] and b>0
        co=catalogue[c['m']].get('cohesion_pa')
        powder=catalogue[c['m']].get('dry_powder',False)
        px=min(widths)/d
        result[k]=dict(material=c['m'],shape=c['shape'],d=d,side=c['side'],cohesionPa=co,
            viscosity=v['mu'],group='viscous' if not grain else 'wet' if wet else 'powder' if powder else 'cohesive' if co else 'dry',
            minNative=min(widths),width=px,maxWidth=max(widths)/d,
            gain=a,raised=b,open=row['stats']['open'],pct=round(100*a/b,2),below=2*a<b,
            required=grain and not wet and (co==0 or powder) and px>=4,flags=v['flags'])
        raw[k]=dict(widthNative=widths,past=[f['past'] for f in fs],
            lifted=[f['past'] for f in up['frames']],empty=[f['past'] for f in run['control']],
            inside=[f['inside'] for f in fs],count=[sum(f['count'].values()) for f in fs],
            forward=[round(sum(b['forward'] for b in f['bandsAtGate'])/sum(f['count'].values()),4) for f in fs],
            grids=[f['grid'] for f in fs])
    return dict(sha=source['hashes'][0],cases=result),raw

def stats(rows):
    result={}
    for group in ['dry','powder','cohesive','viscous','required']:
        cases=[v for v in rows.values() if (v['required'] if group=='required' else v['group']==group)]
        result[group]=dict(total=len(cases),below=sum(v['below'] for v in cases),
                           narrow=sum(v['width']<4 for v in cases),
                           originalFlux=sum('flux' in v['flags'] for v in cases))
    return result

if __name__=='__main__':
    name=sys.argv[1]
    assert name in ['before','after']
    src,control=map(Path,sys.argv[2:])
    data,raw=measure(src,control)
    summary=stats(data['cases'])
    print(name,summary)
    data['summary']=summary
    for k,v in data['cases'].items():
        ts=[6,15,35] if v['shape']=='vessel' else [15,35,59]
        for t in ts:
            shutil.copyfile(src/f'{k}-{t}.png',out/f'{name}-{k}-{t}.png')
        shutil.copyfile(control/f'{k}-{ts[-1]}.png',out/f'{name}-raised-{k}.png')
        v['ticks']=ts
    write(out/(name+'.json'),data)
    save_gzip(out/(name+'-ticks.json.gz'),raw)
    if name=='before':
        assert summary['dry']['below']==24 and summary['cohesive']['below']+summary['powder']['below']==44
        assert summary['viscous']['below']==12
    else:
        old=read(out/'before.json')['cases']
        assert old.keys()==data['cases'].keys()
        bad=[k for k,v in data['cases'].items() if v['below'] and (v['required'] or old[k]['required'])]
        assert not bad,bad
