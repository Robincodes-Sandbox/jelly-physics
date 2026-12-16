"""The material axis is the shipped catalogue, indexed from one."""
import json, tomllib, sys, random, itertools
from pathlib import Path

root=Path(__file__).resolve().parents[2]
catalogue=tomllib.loads((root/'data/materials.toml').read_text())['material']
items={}
for i,row in enumerate(catalogue,1):
    n=row['name']
    f=row['family']
    assert f in ('solid','liquid','granular','gas'), f
    groups=[f]
    if f=='liquid':
        mu=row['viscosity_pa_s']
        rho=row['density_kg_m3']
        groups+=[('thin' if mu<.01 else 'medium' if mu<10 else 'viscous'),
                 ('light' if rho<1000 else 'dense' if rho>=2000 else 'aqueous')]
    if n=='steam' or row['density_kg_m3']<2:groups.append('gas')
    if f=='granular':groups.append('powder' if row['density_kg_m3']<1300 or row.get('cohesion_pa',0)>0 else 'loose')
    if n in ('jelly','gelatin membrane'):groups.append('gel')
    if 'viscosity_sheared_pa_s' in row or 'shear_exponent' in row:groups.append('shear')
    if row.get('carries'):groups.append('suspension')
    if any(k in row for k in ('melted','frozen','vapour','soluble_in')) or n in ('thermite','c4','gunpowder','nitroglycerin','foam','steam'):groups.append('reactive')
    if row['temperature_c']>=80:groups.append('hot')
    if row['temperature_c']<0:groups.append('cold')
    items[n]=dict(id=i,name=n,groups=groups,family=f,rgb=row['colour_rgb'],rho=row['density_kg_m3'],mu=row.get('viscosity_pa_s'),carries=row.get('carries'))
mobile=[n for n,v in items.items() if v['family'] in ('liquid','granular')]
cases=[]
def add(kind,m,shape='none',**opts):
    assert m in items
    ident=f'{kind}-{items[m]["id"]:02}-{shape}'
    if opts:ident+='-'+'-'.join(('+'.join(v) if isinstance(v,list) else str(v)).replace(' ','_') for v in opts.values())
    cases.append(dict(key=ident,kind=kind,m=m,shape=shape,**opts))

for m in items:
    add('single',m)
    if m not in mobile:
        add('fixed',m,'wall')
        continue
    for shape in ('crate','ring','runner'):
        add('bank',m,shape)
    for side in (-1,1):
        add('flow',m,'vessel',side=side)
    add('drain',m,'crate')
for m,other in [('sand','water'),('soil','water'),('flour','water'),('water','oil'),('mercury','water'),
                ('water','honey'),('lava','water'),('jelly','oil'),('brine','oil'),('water','foam')]:
    add('layer',m,'ring',upper=other)
for m in ['lava','water','ice','snow','liquid nitrogen','steam','foam','gunpowder','c4','nitroglycerin','thermite','molten glass']:
    add('change',m,'ring')
add('contact','lava','ring',upper='water')
# Every pair of factor values occurs. Greedy covering array with stable tie order.
axes=[['pixel','two','wide','nested','stack','gap','legacy','saved','placed','staves','boards','chamber','blob','wall','edge','ceiling','floor'],
      ['touch','half','deep'],['water','sand','honey','jelly','gravel','oil'],['still','raise','lower']]
def pairs(row):
    return set(itertools.combinations(enumerate(row),2))
pool=[(row,pairs(row)) for row in itertools.product(*axes)]
missing=set.union(*(s for _,s in pool))
while missing:
    (shape,level,m,change),covered=max(pool,key=lambda p:len(p[1]&missing))
    add('geometry',m,shape,level=level,change=change)
    missing-=covered
for shape in ['crate','chamber','ring','runner','blob']:
    for op in ('onto','beside'):
        for m in ('water','sand'):add('pour',m,shape,op=op)
for m in ('water','sand','oil','mercury','oobleck','jelly','snow','honey'):
    for op in ('dig','insert','undo','reload','pause','speed','mirror'):
        add('edit',m,'ring',op=op)
for op in ('walk','run','jump','land','stand','crouch','exit','swim','crawl','fall','drag','eject','sleep'):
    add('move','sand' if op=='crawl' else 'water',
        'blob' if op in ('swim','crawl') else 'crate' if op in ('fall','drag','eject') else 'ring' if op=='sleep' else 'runner',op=op)
for seed in range(31000,31032):
    rng=random.Random(seed)
    add('fuzz',rng.choice(mobile),rng.choice(['ring','crate','runner','vessel']),seed=seed,
        edits=''.join(rng.choice('rldep') for _ in range(6)))
for m in ('water','oil','sand','honey','jelly','oobleck'):
    for shape in ('chamber','runner'):
        for side in (-1,1):add('through',m,shape,side=side)
cases.sort(key=lambda c:c['kind'] in ('change','contact'))
add('reset','water','none')
for size in range(3):
    for m in ('oil','water','honey','lava','mercury'):
        add('lake',m,'chamber',size=size,layers=['water'],length=300)
for layers in [['water'],['water','oil'],['brine','water','oil'],['honey','brine','water','oil'],
               ['mercury','honey','water','oil'],['sand','water','oil'],['water','jelly','oil']]:
    for m in ('water','honey','lava'):
        if len(layers)==1 and m!='water':continue
        add('lake',m,'none' if m=='water' else 'chamber',size=0,layers=layers,length=300)
for side in (-1,1):
    for shape in ('none','chamber'):add('lake','honey',shape,size=0,layers=['water'],length=300,side=side)
assert len({c['key'] for c in cases})==len(cases)
rules=[
 ('identity','single, fixed','Every ID in isolation, then fixed swatches flanked by water','Positive count or terrain area for requested ID, nonempty image. Zero covered ground samples in a fixed wall.'),
 ('mass','all','Snapshot after each tick (every five in extended lakes), ground runs, body cells, particles, pore and product IDs','Zero unexplained per-ID change in closed runs. Account for edits and phases. A missing physical mass channel is a failure of accounting.'),
 ('safety','all','Tick, positions, velocities, queue and substeps','Finite samples, positive clock advance per step, no device error, speed below 40 m/s, below substep cap.'),
 ('thickness','bank, geometry','Real side banks and registered or legacy silhouette','Nonempty material on both sides, no dry interior or sky below crest minus 2 play px. Opaque legacy and tank walls remain dry.'),
 ('surface','bank, geometry, layer','Connected per-column profile and dry baseline','No wet pixels >1 px above held crest. Error ≤2 play px. No internal holes or alternating rows under the crest.'),
 ('colour','bank, layer','Compare composited centre and both bands with matching material outside','Each layer closer to own flank than opposite where distinguishable. Mean RGB error ≤32 levels in unobstructed centre. No unpainted core.'),
 ('flux','flow, through','Directed pulse from left and right with open twin','Positive downstream gain for a mobile control. At least 25% of matched open gain across an unobstructed part of the footprint. Report zero reference transport separately.'),
 ('residence','flow, through','Overlay integral, mass inside and past footprint vs open per tick','Exit by 36 ticks for vessel or 60 for actor pulses. Final inventory ≤ open plus 50% of initial pulse. No invisible stranded fluid.'),
 ('drain','drain, edit','Remove both banks after rising from below base to above top','Zero residual foreground by two ticks after complete removal. Dry pixels unchanged to 3 RGB levels.'),
 ('layer','layer, contact','Powder under liquid, density pairs, viscous and reactive contact','Both IDs present at placement. Correct front order and zero leaks in each stable band.'),
 ('phase','change, contact','Hot, cold, foam, steam, heat and reaction tools vs open twin','Detect intended transition in both. Compare product IDs and onset within 5 ticks. No substitution from neighbouring IDs.'),
 ('motion','move, pour, flow, through','Player, creature, body and level trajectories against a dry reference','Requested movement ≥1 play px or explicit pose/state transition. Standing drift ≤2 px. Wake after a real sleep. No background through supported interior.'),
 ('state','edit, fuzz, reset','Deterministic edits, save/load, remove, restore, stopped and single steps, time scaling','Same inventory after round trip, zero tick advance on pause, one on step. Restored open mask mismatch ≤1%. Reset leaves no air pixels.'),
 ('mirror','edit mirror, flow','Horizontal reflection with reversed direction','Mirrored filled area differs by ≤5% in held scenes. Directed flow gain within 25% of source count.'),
 ('density','all paired','Compare LOW and HIGH in play coordinates','Same placement and expected coverage class. Held material crest difference ≤2 play px.'),
 ('performance','all paired','Frame dispatch to queue completion per tick vs same workload open','Flag median >120% of control at each density. Report raw timings including short workloads.'),
 ('variants','viewer','Simple, tools, game, camera pan/zoom, flats, CPU fallback and reload','Successful load and advancing state. Zoom/pan must change view without inventory loss on pause. Report unavailable paths.'),
 ('lake','lake','Drop three chamber sizes and five fills, layered and open controls, a pulse from each side. Measure liquid and mesh kinetic plus gravitational energy every five ticks.','Closed pure lake count exact. Dense fills (≥1200 kg/m³) submerge by 5 s. Oil stays afloat. No bursts, nonfinite samples or late net mechanical gain above 1% of initial energy. Also flag >1% peak recovery since 5 s on extended unforced trials. Signed centre transport follows each imposed head. Report layer transport and residual kinetic energy.'),
 ('fuzz','fuzz','Seeds 31000–31031, six actions each','Same safety, count, drain and image rules at each applicable edit. Log every seed and action.')]
def checklist(results=None):
    rows=['# Front plane verification · TEST-W3 · #458','',
          'Generated by `python3.12 tools/front-plane/plan.py checklist` from `data/materials.toml`. Run `node tools/front-plane/run.mjs` from the project root.','',
          '## Decisions before measurement','',
          'One row per invariant, then one per shipped ID. Apply to both densities. Every row links to its recorded series or verdict index after the run. Preserve every exception and original threshold.','',
          '| Check | Scenario | Measurement | Pass threshold | Result | Evidence |','|---|---|---|---|---|---|']
    def status(k):
        if results is None:return 'PENDING | —'
        return results[k]+' | [data](../receipts/TEST-W3/'+k+'.json)'
    for key,where,metric,limit in rules:rows.append(f'| {key} | {where} | {metric} | {limit} | {status(key)} |')
    rows+=['','## Coverage and applicability','',
      f'{len(items)} table rows, {len(mobile)} mobile materials, {len(cases)} generated cases per density plus viewer routes. Cross all IDs with resolution and every mobile ID with the three held silhouettes, both flow directions and drain. Cross paired geometry factors by a deterministic covering array. Explicit interaction pairs and motion scenarios supplement that array.','',
      'Thin <0.01, medium <10 and viscous ≥10 Pa s. Light <1000, aqueous 1000–1999 and dense ≥2000 kg/m³ are density bands. A cohesive or low bulk density grain gets the powder tag. Shear, carried grains, cold (<0 °C), hot (≥80 °C) and reactive tags overlap the base family. All liquid bands, gels in liquid form, granular and powder get the complete mobile set. Use the open twin for naturally slow or jammed flow. The steam table row is tested as a mobile ID and in the phase group. True gas fields, smoke and fire have no supporting crest and are checked by response, not burial.','',
      'Solids including membrane, boards and staves get identity and fixed-wall checks. No flux, pool or drainage is expected from immobile cells. As objects they get the geometry tests. Only materials with a relevant reaction or partner get transition checks. A held shape has no velocity, so use the directed flow and motion scenes for transit. Performance requires an open twin. The CPU oracle and stacked flats do not implement the single-plane shader. Check route behaviour separately.','',
      'Geometry includes '+', '.join(axes[0])+'. Levels cover '+', '.join(axes[1])+'. Variations cover '+', '.join(axes[3])+'. The wide case exceeds the viewport. Ordinary terrain is a negative control.','',
      '## Material axis','','| ID | Material | Groups | Scenarios | Result | Evidence |','|---|---|---|---|---|---|']
    for m,o in items.items():
        kinds=sorted({c['kind'] for c in cases if c['m']==m or c.get('upper')==m or m in c.get('layers',[])})
        rows.append(f"| {o['id']} | {m} | {', '.join(o['groups'])} | {', '.join(kinds)} | {status('id-'+str(o['id']))} |")
    return '\n'.join(rows)+'\n'
if __name__=='__main__':
    if sys.argv[1]=='checklist':
        results=json.loads(Path(sys.argv[2]).read_text()) if len(sys.argv)>2 else None
        (root/'docs/testing/front-plane-checklist.md').write_text(checklist(results))
    else:print(json.dumps(dict(items=items,cases=cases,rules=rules)))
