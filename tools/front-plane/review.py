"""Append a fully recorded sweep to the W3 evidence without rewriting the baseline."""
from pathlib import Path
import json, gzip, sys, shutil

root = Path('docs/receipts/TEST-W3')
def read(path):
    return json.loads(path.read_bytes())

def write(path, data):
    path.write_text(json.dumps(data, indent=2, ensure_ascii=False)+'\n')

def save_gzip(path, obj):
    path.write_bytes(gzip.compress(json.dumps(obj, separators=(',', ':')).encode(), mtime=0))

def add(stage, source):
    v = read(source/'verdicts.json')
    plan = read(source/'plan.json')
    assert len(v['hashes']) == 1 and not v['missing']
    assert v['runs'] == 2*len(plan['cases']) + 12
    assert v['groups']['safety'][0] == v['groups']['variants'][0] == 0
    dest = root/stage
    dest.mkdir(exist_ok=True)
    for d in (1, 2):
        name = f'ticks-{d}.json.gz'
        raw = json.loads(gzip.decompress((source/name).read_bytes()))
        assert len(raw) == len(plan['cases'])
        assert all(r['sha'] == v['hashes'][0] for r in raw)
        shutil.copyfile(source/name, dest/name)
    tests = {}
    setups = read(Path('setups/TEST-W3.json'))
    for r in v['result']:
        errors = {k:e for k,e in r['tests'].items() if e}
        if not errors:
            continue
        if r['c']['kind'] == 'viewer':
            raise RuntimeError(r)
        setups.setdefault(r['key'], dict(c=r['c'],d=r['d']))
        tests[r['key']] = errors
    Path('setups/TEST-W3.json').write_text(json.dumps(setups, separators=(',',':'))+'\n')
    save_gzip(dest/'results.json.gz', v['result'])
    write(dest/'flags.json', tests)
    keep = {k:t for k,t in tests.items() if set(t) - {'performance'}}
    info = dict(stage=stage, sha=v['hashes'][0], runs=v['runs'], nonTiming=len(keep),
                flags=stage+'/flags.json', groups={k:a for k,a in v['groups'].items() if k!='performance'})
    write(dest/'sweep.json', info)
    summary = read(root/'summary.json')
    summary.setdefault('followup',{})[stage] = info
    write(root/'summary.json', summary)
    write(root.with_suffix('.json'), summary)
    print(stage, 'runs',v['runs'],'non-timing flags',len(keep),info['groups'])

if __name__=='__main__':
    add(sys.argv[1], Path(sys.argv[2]))
