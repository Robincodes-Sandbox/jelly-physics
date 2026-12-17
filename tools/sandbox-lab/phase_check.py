"""Compare two complete 360-tick matrix replays. Run only on native Metal.

Use --capture to recapture. Pass --control EXE for the pre-fix release executable,
built at 025f66fd with the same toolchain. The check exits nonzero on any mismatch.
"""
import argparse
import json
import math
import statistics
import subprocess
from read import DATA, DEST, samples, fingerprints

exe='target/release/examples/sandbox_lab'

def replay(mode_a,mode_b):
    bad=[]
    ticks=[]
    total=0
    for g in range(7):
        sizes=[]
        for (t,a),(u,b) in zip(samples(mode_a,g),samples(mode_b,g)):
            assert t==u and len(a)==len(b)==220
            sizes.append(t)
            count=0
            for i,(p,q) in enumerate(zip(fingerprints(a),fingerprints(b))):
                total+=1
                if p!=q:
                    count+=1
                    bad.append(i+220*g)
            ticks.append([g,t,count])
        assert sizes==[1,5,15,*range(30,358,30),358,359,360]
    return dict(samples=total, mismatches=len(bad),chambers=len(set(bad)),series=ticks)

def workload(a,b):
    xs=[]
    for mode in [a,b]:
        for row in (DATA/f'{mode}.tsv').read_text().splitlines():
            _,k,*v=row.split('\t')
            if k=='tick':
                times=json.loads(v[0])
                assert len(times)==90
                xs.extend(times[10:])
    assert len(xs)==1120
    return dict(n=len(xs),median=round(statistics.median(xs),4),
                p95=round(sorted(xs)[math.ceil(len(xs)*.95)-1],4))

def run(args):
    if args.capture:
        subprocess.run(['cargo','build','--release','--offline','-p','jp-harness','--example','sandbox_lab'],check=True)
        for name in ['fixed','check']:
            subprocess.run([exe,name,'360',DATA],check=True)
        if args.control:
            for tool,mode in [(args.control,'before'),(exe,'after'),(exe,'two'),(args.control,'last')]:
                subprocess.run([tool,'bench_'+mode,'90',DATA],check=True)
    # Keep the measured failing baseline even after a new sweep replaces the raw chambers.
    receipt=DEST/'phase.json'
    baseline=json.loads(receipt.read_text())['before'] if receipt.exists() else replay('left','again')
    out={'before':baseline,'after':replay('fixed','check')}
    if (DATA/'bench_last.tsv').exists() and (not args.capture or args.control):
        out['timing']=[workload('bench_before','bench_last'),workload('bench_after','bench_two')]
        print(out['timing'])
    print('Divergent chambers',out['before']['chambers'],'to',out['after']['chambers'])
    assert out['after']['mismatches']==0, out['after']['series']
    (DEST/'phase.json').write_text(json.dumps(out,separators=(',',':'))+'\n')

if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--capture',action='store_true')
    parser.add_argument('--control')
    run(parser.parse_args())
