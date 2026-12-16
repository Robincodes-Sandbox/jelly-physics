"""#464. Attribute added motion flags by reproducing them on the original binary."""
import hashlib
import subprocess
import sys
from pathlib import Path
from review import read, write, root

out = root/'motion-base'
out.mkdir(exist_ok=True)
baseline, reviewed, *repeats = map(Path,sys.argv[1:])

def viewer(commit):
    wasm = subprocess.check_output(['git','show',commit+':public/viewer/gpu/jp_webgpu_bg.wasm'])
    return hashlib.sha256(wasm).hexdigest()

def flags(folder,sha):
    results = read(folder/'verdicts.json')
    assert results['hashes']==[sha] and not results['missing']
    return {r['key']:r['tests']['motion'] for r in results['result'] if 'motion' in r['tests']}

def trace(folder,key,sha,reference):
    run = read(folder/(key+'.json'))
    assert run['sha']==sha and run['c']==reference['c'] and run['d']==reference['d']
    assert [r['t'] for r in run['frames']]==[r['t'] for r in reference['frames']]
    rows = [[r['t'],r['supported'],r['missing'],r['gaps']] for r in run['frames']]
    bad = [r for r in rows if r[2]]
    assert all(sum(gaps.values())==missing for _,_,missing,gaps in rows)
    return dict(peak=max(bad,key=lambda r:r[2]) if bad else None,events=bad,
                supportedByTick=[r[1] for r in rows],inspection='markers' in run['frames'][0])

base_sha = viewer('22c76aa1')
review_sha = viewer('07684bfe')
old, new = flags(baseline,base_sha),flags(reviewed,review_sha)
assert old.keys()==new.keys()
before,after = [{k for k,v in group.items() if v} for group in (old,new)]
assert (len(old),len(before),len(after))==(278,54,56)
assert before-after=={'flow-03-vessel--1-1','flow-08-vessel--1-1'}
changed = {}
replay = [flags(folder,base_sha) for folder in repeats]
for k in sorted(after-before):
    ref = read(reviewed/(k+'.json'))
    attempts = []
    for num,(folder,tests) in enumerate(zip(repeats,replay)):
        if k not in tests:
            continue
        rec = trace(folder,k,base_sha,ref)
        rec['run'] = num
        assert bool(tests[k])==bool(rec['peak'])
        attempts.append(rec)
    assert any(r['peak'] for r in attempts[:2]),k
    changed[k]=dict(recipe=ref['c'],density=ref['d'],
                    original=trace(baseline,k,base_sha,ref),
                    reviewed=trace(reviewed,k,review_sha,ref),baseRepeats=attempts)
    assert not changed[k]['original']['peak'] and changed[k]['reviewed']['peak']
assert set(changed)=={'move-02-runner-land-1','move-02-crate-fall-1',
                      'through-05-runner--1-2','through-54-runner-1-2'}
write(out/'comparison.json',dict(base=base_sha,reviewed=review_sha,
    columns=['tick','supported','missing','categories'],motionTests=len(old),
    originalFlags=sorted(before),reviewedFlags=sorted(after),
    cleared=sorted(before-after),added=changed))
for k,v in changed.items():
    print(k,v['reviewed']['peak'],[(q['run'],q['peak']) for q in v['baseRepeats']])
