"""0164. Measure the same pairs in whole W3 runs and in short motion repeats."""
from collections import Counter
from pathlib import Path
from shutil import copyfile
import sys
from review import read, write, root, save_gzip
from wake import matrix, cols

out = root/'water-wake'
out.mkdir(exist_ok=True)
old, new, before, after = map(Path,sys.argv[1:])
stages = ('before','after')
focus = 'move-02-runner-run-2'
audit = 'move-02-runner-exit-2'

def motion(folder,stage):
    v = read(folder/'verdicts.json')
    assert len(v['hashes'])==1 and not v['missing'] and v['runs']==26
    cases = {}
    counts = Counter()
    for r in v['result']:
        k = r['key']
        run = read(folder/(k+'.json'))
        assert run['sha']==v['hashes'][0] and r['c']['kind']=='move'
        assert not r['tests']['safety']
        if r['c']['m']!='water':
            continue
        rows = run['frames']
        assert [q['t'] for q in rows]==list(range(60 if run['c']['op']!='sleep' else 690))
        total = Counter(frames=len(rows),missing=sum(q['missing'] for q in rows))
        for q in rows:
            total.update(q['markers'])
        counts.update(total)
        cases[k] = dict(counts=total,series=[[q['t'],q['markers']['seams'],q['markers']['strands'],q['missing']] for q in rows])
        if k in (focus,audit):
            f = rows[8]
            cases[k].update(player=f['player'],tick=f['tick'],stock=f['count'],frame=f['markers'])
            for mask in ['', '-all']:
                name=f'{k}-8{mask}.png'
                copyfile(folder/name,out/(stage+'-'+name))
    assert len(cases)==24
    return dict(hash=v['hashes'][0],cases=cases,counts=counts)

def compare():
    runs = {stage:motion(src,stage) for stage,src in zip(stages,(before,after))}
    a,b = runs.values()
    assert a['hash']!=b['hash'] and a['cases'].keys()==b['cases'].keys()
    for key in [focus,audit]:
        x,y = [r['cases'][key] for r in (a,b)]
        assert x['tick']==y['tick'] and x['stock']==y['stock']
        assert max(abs(u-v) for u,v in zip(x['player'][:2],y['player'][:2]))<1
    # The highlighted wake must improve without excluding other motion trials.
    for key in ('seams','strands'):
        assert a['cases'][focus]['frame'][key]>b['cases'][focus]['frame'][key]
    def marks(r):
        return sum(r['counts'][field] for field in cols[:2])
    assert marks(b)<marks(a)
    summary={'target':runs,'columns':['sample','seams','strands','missing']}
    if new.name!='short':
        src = read(root/'sources/ranks.json')
        leaders = sorted(src['pair'],key=lambda r:-r['after']['total'])
        assert leaders[0]['name']==['water','move']
        series = {}
        for stage,folder in zip(stages,(old,new)):
            v = read(folder/'verdicts.json')
            sha, = v['hashes']
            assert sha==(src['after']['sha'] if stage=='before' else b['hash'])
            result,trace = matrix(folder,sha)
            series[stage]=trace
            water = Counter()
            player = Counter()
            for r in v['result']:
                if r['c']['kind']!='move' or r['c']['m']!='water':
                    continue
                frames=trace[r['key']]
                parts=Counter(cases=1,frames=len(frames))
                for row in frames:
                    parts.update(dict(zip(cols,row[1:])))
                water.update(parts)
                if r['c']['shape']=='runner':
                    player.update(parts)
                runs[stage]['cases'][r['key']]['matrix']=parts
            assert water['cases']==24
            result['groups']['water']=water
            assert player['cases']==14
            result['groups']['player']=player
            result['nonTiming']=sum(any(x for k,x in r['tests'].items() if k!='performance') for r in v['result'])
            summary[stage]=result
        assert series['before'].keys()==series['after'].keys()
        for key,rows in series['before'].items():
            assert [x[0] for x in rows]==[x[0] for x in series['after'][key]],key
        for k in ['water','all']:
            left,right=[summary[t]['groups'][k] for t in stages]
            print(k,left,right)
            if k=='water':
                assert sum(left[f] for f in cols[:2])==9194
                assert sum(right[f] for f in cols[:2])<9194
        save_gzip(out/'ticks.json.gz',series)
    for k,r in runs.items():
        print(k,r['counts'],r['cases'][focus]['frame'])
    write(out/'results.json',summary)

if __name__=='__main__':
    compare()
