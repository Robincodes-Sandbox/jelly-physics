"""#479. Compare W3 inspector pixel counts without folding in UI or timing."""
import sys, shutil
from pathlib import Path
from collections import Counter, defaultdict
from review import read, write, save_gzip, root

out=root/'wake'
cols=['seams','strands','rawSeams','rawStrands']
def tick35(folder):
    out.mkdir(exist_ok=True)
    result={}
    for stage in ('before','after'):
        result[stage]={}
        for d in (1,2):
            key=f'flow-03-vessel--1-{d}'
            run=read(Path(folder+stage)/(key+'.json'))
            frames=run['frames']
            r=frames[35]
            assert len(frames)==36 and r['t']==35 and sum(r['count'].values())==660*d*d
            for t in [15,25,35]:
                for suffix in ['','-all','-depth','-seams','-strands']:
                    shutil.copyfile(Path(folder+stage)/f'{key}-{t}{suffix}.png',out/f'{stage}-{d}-{t}{suffix}.png')
            result[stage][d]=dict(sha=run['sha'],count=r['count'],past=r['past'],**r['markers'])
    for d in (1,2):
        a,b=(result[k][d] for k in ['before','after'])
        assert a['past']==b['past'] and a['sha']!=b['sha']
        assert b['seams']*4<a['seams'] and b['strands']<a['strands'],b
    write(out/'frame.json',result)
    print(result)

def matrix(src,sha):
    verdict=read(src/'verdicts.json')
    assert verdict['hashes']==[sha] and verdict['runs']==1260 and not verdict['missing']
    rows={}
    totals=defaultdict(Counter)
    for case in verdict['result']:
        key=case['key']
        kind=case['c']['kind']
        if kind=='viewer':continue
        run=read(src/(key+'.json'))
        assert run['sha']==sha
        f=run['frames']
        data=[[r['t']]+[r['markers'][k] for k in cols] for r in f]
        assert data and all(0<=s<=sr and 0<=t<=tr for _,s,t,sr,tr in data)
        rows[key]=data
        for group in ['all','high' if run['d']==2 else 'low',kind]:
            totals[group].update(cases=1,frames=len(f))
            totals[group].update(dict(zip(cols,map(sum,zip(*(r[1:] for r in data))))))
    assert len(rows)==1248
    return dict(sha=sha,groups=totals,originalJudge=verdict['groups']),rows

def compare(before,after):
    frame=read(out/'frame.json')
    summary={}
    trace={}
    for stage,folder in [('before',before),('after',after)]:
        summary[stage],trace[stage]=matrix(Path(folder),frame[stage]['1']['sha'])
    assert trace['before'].keys()==trace['after'].keys()
    for k,a in trace['before'].items():
        assert [x[0] for x in a]==[x[0] for x in trace['after'][k]],k
    a,b=[summary[s]['groups']['all'] for s in ['before','after']]
    print(a,b)
    summary['columns']=['frame']+cols
    save_gzip(out/'markers.json.gz',trace)
    write(out/'matrix.json',summary)
    assert b['seams']<a['seams'] and b['strands']<a['strands']

if __name__=='__main__':
    if len(sys.argv)==2:tick35(sys.argv[1])
    else:compare(*sys.argv[1:])
