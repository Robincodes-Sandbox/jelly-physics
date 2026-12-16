"""Rank marked W3 pixels by recipe material and scenario. See ADR 0162."""
from collections import Counter, defaultdict
from pathlib import Path
from shutil import copyfile
import sys
from review import read, write, save_gzip, root
from wake import matrix, cols

out = root/'sources'
out.mkdir(exist_ok=True)
stages = ['before','after']

def rank(folder):
    verdict = read(folder/'verdicts.json')
    counts, series = matrix(folder,verdict['hashes'][0])
    result = {k:defaultdict(Counter) for k in ['pair','material','scenario']}
    for case in verdict['result']:
        k = case['key']
        c = case['c']
        if c['kind']=='viewer':
            continue
        rows = series[k]
        group = (c['m'], c['kind'])
        for label, key in zip(result,[group, *group]):
            row = result[label][key]
            row.update(cases=1,frames=len(rows))
            row.update(dict(zip(cols,map(sum,zip(*(r[1:] for r in rows))))))
    for groups in result.values():
        for row in groups.values():
            row['total'] = row['seams']+row['strands']
        for field in ['cases','frames',*cols]:
            assert sum(row[field] for row in groups.values())==counts['groups']['all'][field]
    counts['nonTiming'] = sum(any(v for k,v in r['tests'].items() if k!='performance')
                              for r in verdict['result'])
    return counts,series,result

def capture(folder,stage,item,sha):
    name = item['name'][0]
    paths = sorted(folder.glob('flow-*-vessel--1-2.json'))
    run, = [x for x in map(read,paths) if x['c']['m']==name]
    assert run['sha']==sha
    frames = run['frames']
    if stage=='before':
        item['case'] = run['c']['key']+'-2'
        item['tick'] = max(frames,key=lambda r:sum(r['markers'][k] for k in cols[:2]))['t']
    assert item['case']==run['c']['key']+'-2'
    t = item['tick']
    assert frames[t]['t']==t and len(frames)==36
    prefix = item['case']+'-'+str(t)
    for suffix in ['', '-all', '-seams', '-strands']:
        copyfile(folder/(prefix+suffix+'.png'),out/(stage+'-'+prefix+suffix+'.png'))
    item[stage+'Frame'] = frames[t]['markers']
    return [(r['t'],r['count'],r['past']) for r in frames]

def compare(before,after,old_shots,new_shots):
    summary,trace,groups = {},{},{}
    for stage,folder in zip(stages,[before,after]):
        summary[stage],trace[stage],groups[stage] = rank(folder)
    assert trace['before'].keys()==trace['after'].keys()
    for k,a in trace['before'].items():
        assert [r[0] for r in a]==[r[0] for r in trace['after'][k]],k
    for label,old in groups['before'].items():
        keys = sorted(old, key=lambda k:(-old[k]['total'],k))
        summary[label] = [dict(name=k, before=old[k], after=groups['after'][label][k]) for k in keys]
    assert summary['before']['sha']!=summary['after']['sha']
    for item in summary['pair'][:5]:
        a,b = [capture(folder,stage,item,summary[stage]['sha'])
               for stage,folder in zip(stages,[old_shots,new_shots])]
        assert a==b, item['name']
        item['past'] = [r[-1] for r in a]
        assert item['after']['total'] < item['before']['total']
    summary['columns'] = ['tick',*cols]
    for k in ['all','flow']:
        a,b = (summary[s]['groups'][k] for s in stages)
        print(k,a,b)
        assert b['seams']<a['seams'] and b['strands']<a['strands']
    write(out/'ranks.json',summary)
    save_gzip(out/'markers.json.gz',trace)

if __name__=='__main__':
    compare(*map(Path,sys.argv[1:]))
