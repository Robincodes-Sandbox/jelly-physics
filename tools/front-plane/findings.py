"""Join the latest sweep with case-level explanations and original timing selection."""
import sys, gzip, json
from collections import Counter
from pathlib import Path
from review import root,read,write
from plan import items

stage=sys.argv[1]
dest=root/stage
def unzip(name):
    return json.loads(gzip.decompress((dest/(name+'.json.gz')).read_bytes()))

pulses=read(root/'transport/pulses.json')
timed=root/'timing/survivors.json'
repeated=read(timed) if timed.exists() else {}
flags={}
observations={}
for d in (1,2):
    for case in unzip('ticks-'+str(d)):
        c=case['c']
        key=c['key']+'-'+str(d)
        frames=case['frames']
        if any(f.get('missing') for f in frames):
            totals=Counter()
            for f in frames:
                totals.update(f.get('gaps',{}))
            assert sum(totals.values())==sum(f['missing'] for f in frames)
            observations[key]=(dict(totals),max(frames,key=lambda f:f['missing'])['t'],
                               sum(f['missing']>0 for f in frames),len(frames))
rows=unzip('results')
assert len(rows)==1260
for r in rows:
    k,c,t=r['key'],r['c'],r['tests']
    findings={}
    for rule,failures in t.items():
        if not failures or rule=='performance':continue
        if rule in ('flux','residence'):
            p=pulses[k]
            reason=f"Contact with {c['shape']}, {p['contact']}. Peak downstream {r['stats']['gain']} vs {r['stats']['open']} open. Raised control {p['raised']['gain']} vs {p['raised']['open']}."
            if any('invisible' in str(f) or 'skin' in str(f) for f in failures):raise ValueError((k,failures))
        elif rule=='motion':
            labels=[]
            for f in failures:
                if f[0]=='crawl':labels.append('Crawl below 1 px within 60 ticks.')
                elif f[0]=='missing under flanks':
                    totals,peak,duration,length=observations[k]
                    main=max(totals,key=totals.get)
                    cause={'translucent':'Partial opacity on the sheet or silhouette.',
                           'open':'The surface dips between the two banks and stays open above.',
                           'detached':'A sheet has air beneath it. This may include detached rows.',
                           'enclosed':'Opaque above and below within four pixels. The check cannot distinguish bubbles from gaps in the projection.'}
                    labels.append(f'{duration} of {length} frames, worst at tick {peak}. '+cause[main]+
                                  ' Below 240 alpha, cumulative samples. '+', '.join(name+' '+str(n) for name,n in totals.items() if n)+'.')
                else:raise ValueError((k,f))
            reason=' '.join(labels)
        elif rule=='colour' and k=='bank-30-ring-2':
            reason='The two 3 by 3 play-pixel patches contain different proportions of suspended beans.'
        elif rule=='mass' and c['kind']=='change':
            if c['m']=='steam':reason='Blocked source. The gas stock balances but the requested source emitted nothing.'
            elif c['m'] in ('gunpowder','c4','nitroglycerin','thermite'):reason='Reagent consumed without an independent mass tally. See rock, body and product inventory by tick.'
            else:raise ValueError((k,failures))
        elif rule=='phase':
            reason={'steam':'Source occluded by the coarse ring mask.','gunpowder':'Different event onset near the breakable wall.','c4':'Gravel from the damaged wall changes the observed set of products.','lava':'Water exposure changes when the wall redirects the two materials.'}[c['m']]
        else:raise ValueError((k,rule,failures))
        findings[rule]=dict(detail=failures,reason=reason)
    if k in repeated:
        findings['performance']=dict(detail=repeated[k]['trials'],reason='Paired timings exceeded 120% in at least two isolated trials. Includes work simulating the object.')
    if findings:flags[k]=findings
write(dest/'explained.json',flags)
data=read(root/'summary.json')
counts=Counter(rule for x in flags.values() for rule in x)
current=dict(stage=stage,runs=len(rows),flags=len(flags),groups=dict(counts),timing=len(repeated) if timed.exists() else None,
             original=data['failed'],details=stage+'/explained.json',verdict='WRONG' if flags else 'PENDING' if not timed.exists() else 'PASS')
# Preserve the disposition of every original failure, including cases
# where one rule recovered and a different one still fires.
original={}
for r in read(root/'results.json'):
    k=r['key']
    earlier={name for name,x in r['tests'].items() if x}
    if not earlier:continue
    original[k]={}
    for rule in sorted(earlier):
        if rule=='performance' and not timed.exists():
            state='awaiting idle host'
        elif rule in flags.get(k,{}):
            state='flagged'
        elif rule=='performance':
            state='did not repeat'
        else:
            state='passed this sweep'
        original[k][rule]=state
assert len(original)==current['original']
write(dest/'baseline.json',original)
current['originalStatus']=dict(Counter(status for rules in original.values() for status in rules.values()))
current['newCases']=sorted(set(flags)-set(original))
current['sha']=read(dest/'sweep.json')['sha']
current['gates']=read(dest/'gates.json')
current['ledger']=read(root/'transfers/totals.json')
current['extended']=[{k:r[k] for k in ['label','key','raw','coupled','endPercent','fluidK']} for r in read(root/'energy/recovery.json')]
current['energyUnits']='Recovery in percent of initial energy since tick 300, kinetic energy in joules.'
current['extendedFlags']=[r['key'] for r in current['extended'] if r['label']=='Follow-up' and r['raw']>1]
current['evidence']={'motion':'coverage/','transport':'transport/','transfer':'transfers/',
                     'energy':'energy/','timing':'timing/','baseline':stage+'/baseline.json'}
if not timed.exists():
    current['timingEvidence']={'selection':'timing/selection.json','cases':298,'idleSamples':180,'status':'Host busy. Standalone times excluded.'}
data['latest']=current
write(root/'summary.json',data)
write(root.with_suffix('.json'),data)
print(stage, current['verdict'], current['flags'], current['groups'])

path=Path('docs/testing/front-plane-checklist.md')
text=path.read_text().split('## Follow-up sweeps')[0].rstrip()
lines=['','## Follow-up sweeps','','All thresholds above are unchanged. The first table and material matrix preserve the original sweep. Each later stage retains both raw sample archives by quality. The performance row uses only isolated repeats.','',
       '| Stage | Runs | Flagged outside timing | Evidence |','|---|---|---|---|']
for s,row in data['followup'].items():
    lines.append(f"| {s} | {row['runs']} | {row['nonTiming']} | [Sweep](../receipts/TEST-W3/{s}/sweep.json) |")
lines+=['','| Check | Latest flagged / tested | Evidence |','|---|---|---|']
for rule,(_,total) in data['groups'].items():
    if rule=='performance':
        value=f'{len(repeated)} / 298' if timed.exists() else 'Pending idle window'
        evidence='timing/'
    else:
        value=f'{counts[rule]} / {total}'
        evidence=stage+'/explained.json' if counts[rule] else stage+'/sweep.json'
    lines.append(f'| {rule} | {value} | [Details](../receipts/TEST-W3/{evidence}) |')
lines+=['','## Latest per material','','A multi-material run contributes to every named input. Counts exclude unverified timings. [Original flagged cases by rule](../receipts/TEST-W3/'+stage+'/baseline.json).','',
        '| ID | Material | Flagged / tested | Rules |','|---|---|---|---|']
for name,props in items.items():
    keys=[r['key'] for r in rows if name in [r['c'].get('m'),r['c'].get('upper'),*r['c'].get('layers',[])]]
    failed=[flags[k] for k in keys if k in flags]
    rules=sorted({rule for x in failed for rule in x})
    lines.append(f"| {props['id']} | {name} | {len(failed)} / {len(keys)} | {', '.join(rules) or 'Pass'} |")
path.write_text(text+'\n'+'\n'.join(lines)+'\n')
