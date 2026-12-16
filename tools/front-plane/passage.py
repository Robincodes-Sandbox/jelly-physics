"""Compare paired W3 pulses. Keep the original keys even across seed changes."""
from collections import Counter
from pathlib import Path
import json, shutil, sys, tomllib
from review import read, write, save_gzip, root
from routes import proof

out=root/'paths'
materials={x['name']:x for x in tomllib.loads(Path('data/materials.toml').read_text())['material']}
def gain(series):
    return max(series)-series[0]

def measure(contact,raised,key):
    def load(folder):
        r=read(folder/(key+'.json'))
        assert r['c']['key']+'-'+str(r['d'])==key
        return r
    a,b=load(contact),load(raised)
    c,d=a['c'],a['d']
    assert b['c']==dict(c,contrast='clear') and a['sha']==b['sha']
    fs=a['frames']
    assert len(fs)==len(b['frames'])==(36 if c['kind']=='flow' else 60)
    for i,j in zip(fs,b['frames']):
        assert i['t']==j['t']
        for f in [i,j]:
            assert f['past']==f['bandsAtGate'][2]['n']
            assert sum(f['count'].values())==sum(band['n'] for band in f['bandsAtGate'])
    assert fs[0]['count']==b['frames'][0]['count']
    paths=[proof(f['grid'],c,d) for f in fs]
    opened=sum(bool(p['route']) for p in paths)
    assert opened in (0,len(fs)), 'report intermittent blockage separately'
    def series(frames):
        return [f['past'] for f in frames]
    past=series(fs)
    lifted=series(b['frames'])
    assert gain(lifted)>0, 'no downstream control'
    outcome='dam' if not opened else 'below' if 2*gain(past)<gain(lifted) else 'pass'
    evidence=dict(past=past,raised=lifted,inside=[f['inside'] for f in fs],
                  visible=[f['bandsAtGate'][2]['visible'] for f in fs],
                  openControl=series(a['control']),masks=[])
    grids={}
    for p,f in zip(paths,fs):
        full=dict(**f['grid'],**p)
        k=json.dumps(full,separators=(',',':'))
        if k not in grids:
            grids[k]=len(evidence['masks'])
            evidence['masks'].append(dict(**full,ticks=[]))
        evidence['masks'][grids[k]]['ticks'].append(f['t'])
    return dict(sha=a['sha'],n=len(fs),opened=opened,low=sum(p['withinHead'] for p in paths),
                gain=gain(past),raised=gain(lifted),outcome=outcome,
                firstExit=next((i for i,x in enumerate(past) if x>past[0]),None),
                remaining=fs[-1]['inside']),evidence

def pictures(folder,key,tag,ts):
    result=[]
    for t in ts:
        src=folder/f'{key}-{t}.png'
        dst=out/(tag+'-'+src.name)
        shutil.copyfile(src,dst)
        result.append(dst.name)
    return result

def index(folder):
    return {r['key']:r for r in read(folder/'verdicts.json')['result']}

def report(contact,raised,old,new,lift):
    flags=read(root/'energy/explained.json')
    original={k:v for k,v in flags.items() if 'flux' in v or 'residence' in v}
    assert len(original)==57 and all('flux' in v for v in original.values())
    assert sum('residence' in v for v in original.values())==20
    before=index(contact)
    player=index(new)
    baseline=index(old)
    assert len(before)==212 and len(player)==138 and set(player)==set(baseline)
    def residuals(rows):
        return {k:{t:v for t,v in r['tests'].items() if v and t!='performance'}
                for k,r in rows.items() if any(v for t,v in r['tests'].items() if t!='performance')}
    write(out/'player.json',dict(before=residuals(baseline),after=residuals(player)))
    archive={}
    cases={}
    for key,r in sorted(before.items()):
        c=r['c']
        m=c['m']
        p=materials[m]
        mu=p.get('viscosity_pa_s')
        group=('cohesive' if m in ['honey','jelly','wet sand','oobleck'] else
               'granular' if p['family']=='granular' else
               'runny' if mu<materials['honey']['viscosity_pa_s'] else 'viscous')
        runner=c['shape']=='runner'
        start=old if runner else contact
        a,raw=measure(start,raised,key)
        b,updated=measure(new,lift,key) if runner else (a,None)
        archive[key]=dict(before=raw,after=updated)
        tags=[k for k in ['flux','residence'] if k in original.get(key,{})]
        if tags:
            assert a['outcome']!='pass',(key,a)
        ts=[15,35,59] if c['kind']=='through' else [6,15,35]
        images=dict(before=pictures(start,key,'before',ts),
                    raised=pictures(raised,key,'raised',ts[-1:]))
        if runner:
            images['after']=pictures(new,key,'after',ts)
            images['control']=pictures(lift,key,'control',ts[-1:])
        oldTests=flags.get(key,{})
        cases[key]=dict(material=m,group=group,mu=mu,sheared=p.get('viscosity_sheared_pa_s'),
            shape=c['shape'],side=c['side'],d=r['d'],flags=tags,
            original=oldTests['flux']['detail'][0][0] if tags else None,
            before=a,after=b if runner else None,ticks=ts,images=images,
            proof=raw['masks'][0]['route'],latestFlags=[name for name in ['flux','residence']
                if (player[key] if runner else r)['tests'][name]])
    def totals(subset):
        def count(x,phase):
            return Counter((v[phase] or v['before'])['outcome'] for v in x)
        return dict(n=len(subset),before=dict(count(subset,'before')),after=dict(count(subset,'after')))
    summary={k:totals([v for v in cases.values() if k in v['flags'] or k==v['group']])
             for k in ['flux','residence','runny','cohesive','viscous','granular']}
    summary['all']=totals(list(cases.values()))
    summary['samples']={metric:sum(v['before'][metric] for v in cases.values()) for metric in ['opened','low','n']}
    summary['originalSamples']={metric:sum(v['before'][metric] for v in cases.values() if v['flags']) for metric in ['opened','low','n']}
    summary['playerSamples']={metric:sum(v['after'][metric] for v in cases.values() if v['after']) for metric in ['opened','low','n']}
    summary['afterFlags']=dict(Counter(t for v in cases.values() for t in v['latestFlags']))
    summary['fixes']=[k for k,v in cases.items() if v['group']=='runny' and v['before']['outcome']=='below']
    for rule in ['flux','residence']:
        rows=[r for r in cases.values() if rule in r['flags']]
        summary[rule]['split']={'a':sum(r['before']['outcome']=='dam' for r in rows),
                                'b':sum(r['before']['outcome']=='below' for r in rows)}
        summary[rule]['groups']=dict(Counter(r['group'] for r in rows))
    assert len(summary['fixes'])==4, 'recheck the matched baseline and catalogue'
    assert sum(s['after'] is not None for s in cases.values())==24
    write(out/'cases.json',cases)
    save_gzip(out/'grids.json.gz',archive)
    write(out/'totals.json',summary)
    print(json.dumps(summary,indent=1))
    assert not summary['runny']['after'].get('below'), 'open-path runny flux below half'

if __name__=='__main__':
    report(*map(Path,sys.argv[1:]))
