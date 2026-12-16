"""Compare motion flags by dominant type. Keep tied maxima in raster order."""
import sys
from pathlib import Path
from collections import Counter
from review import read, write, root, save_gzip
from wake import matrix

dest = root/'enclosed'
dest.mkdir(exist_ok=True)
def audit(src,sha):
    v = read(src/'verdicts.json')
    assert v['hashes']==[sha] and not v['missing'] and v['runs']==1260
    groups = Counter()
    rows = {}
    for r in v['result']:
        if not r['tests'].get('motion'):
            continue
        key = r['key']
        if not any(x[0]=='missing under flanks' for x in r['tests']['motion']):
            groups['travel']+=1
            rows[key]=dict(cause='travel',observations=r['tests']['motion'])
            continue
        f = read(src/(key+'.json'))['frames']
        counts = Counter()
        for t in f:
            assert sum(t['gaps'].values())==t['missing']
            counts.update(t['gaps'])
        cause = counts.most_common(1)[0][0]
        groups[cause]+=1
        peak = max(f,key=lambda t:t['gaps'][cause])
        rows[key]=dict(cause=cause,totals=counts,sample=peak['t'],peak=peak['gaps'][cause])
    assert len(rows)==v['groups']['motion'][0]
    print(src,groups,len(rows))
    return dict(hash=sha,groups=groups,flags=len(rows),rows=rows,
                nonTiming=sum(any(x for k,x in r['tests'].items() if k!='performance') for r in v['result']))

original,baseline,*later=map(Path,sys.argv[1:])
old = read(root/'water-wake/results.json')
r = dict(original=audit(original,old['before']['sha']),before=audit(baseline,old['after']['sha']))
assert [r[k]['flags'] for k in r]==[54,53]
write(dest/'split.json',r)
if later:
    final,=later
    sha,=read(final/'verdicts.json')['hashes']
    assert sha!=r['before']['hash']
    r['after']=audit(final,sha)
    assert read(dest/'pair.json')['sand']['sha']==sha
    before=r['before']['rows']
    after=r['after']['rows']
    cleared=sorted(before.keys()-after.keys())
    added=sorted(after.keys()-before.keys())
    cohort=[k for k,row in before.items() if row['cause']=='enclosed']
    def enclosed_total(folder):
        return sum(t['gaps']['enclosed'] for k in cohort for t in read(folder/(k+'.json'))['frames'])
    r['changes']=dict(cleared=cleared,added=added,
                      cohort=dict(keys=cohort,cleared=sorted(set(cohort)&set(cleared)),
                                  before=enclosed_total(baseline),after=enclosed_total(final)))
    print(r['changes'])
    data={}
    for stage,path in [('before',baseline),('after',final)]:
        summary,data[stage]=matrix(path,r[stage]['hash'])
        r[stage]['counts']=summary['groups']['all']
        print(stage,r[stage]['counts'])
    assert data['before'].keys()==data['after'].keys()
    for k,rows in data['before'].items():
        assert [q[0] for q in rows]==[q[0] for q in data['after'][k]]
    save_gzip(dest/'markers.json.gz',data)
    write(dest/'matrix.json',r)
