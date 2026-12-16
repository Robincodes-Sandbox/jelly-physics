"""Rebuild the contact and wake plates from matched raw experiments."""
from pathlib import Path
import shutil,sys
from review import root, read, write

before,after,crate=map(Path,sys.argv[1:])
out=root/'coverage'
out.mkdir(exist_ok=True)
plates=[
 ('through-03-chamber-1-1',35,467,'Sand crossing the skin','Samples without an opaque neighbour, all ticks'),
 ('geometry-03-edge-half-raise-2',3,465,'Sand against a wall','Exposed pixels'),
 ('geometry-15-edge-deep-lower-2',3,465,'Honey against a wall','Exposed pixels'),
 ('geometry-03-ceiling-half-raise-2',3,465,'Sand against a suspended platform','Exposed pixels'),
 ('geometry-15-chamber-deep-lower-2',3,466,'Lowering the honey','Clear samples after the fixture edit'),
 ('geometry-03-nested-touch-still-1',0,474,'Sand at the rim','Samples above the crest'),
 ('geometry-08-saved-touch-still-2',0,474,'Gravel at the rim','Samples above the crest'),
 ('move-02-crate-eject-2',5,464,'A lifting crate','Gaps between shoulders at tick 5')]
gallery=[]
for key,t,n,title,measure in plates:
    pair=[]
    for prefix,path in [('before',crate if n==464 else before),('after',after)]:
        src=path/(key+'-'+str(t)+'.png')
        name=prefix+'-'+src.name
        shutil.copyfile(src,out/name)
        run=read(path/(key+'.json'))
        frame=run['frames'][t]
        if n==467:
            value=sum(a['n']-a['visible'] for f in run['frames'] for a in f['bandsAtGate'][1:])
        else:
            value=frame[{464:'missing',465:'exposed',466:'holes',474:'above'}[n]]
        pair.append(dict(image=name,value=value))
    gallery.append(dict(key=key,t=t,ticket=n,title=title,measure=measure,pair=pair))
    print(key,pair[0]['value'],pair[1]['value'])
write(out/'gallery.json',gallery)
for shot in ('flow-21-vessel-1-2-35','move-02-crate-drag-2-15','move-02-crate-eject-2-12','through-05-chamber-1-2-12'):
    shutil.copyfile(after/(shot+'.png'),out/(shot+'.png'))
if (after/'verdicts.json').exists():
    cases={}
    for r in read(after/'verdicts.json')['result']:
        if not r['stats'].get('missing') or 'motion' not in r['tests']:
            continue
        frames=read(after/(r['key']+'.json'))['frames']
        peak=max(frames,key=lambda x:x['missing'])
        totals={k:sum(f['gaps'][k] for f in frames) for k in peak['gaps']}
        assert sum(totals.values())==sum(f['missing'] for f in frames)
        cases[r['key']]=dict(peak=peak['missing'],tick=peak['t'],duration=sum(f['missing']>0 for f in frames),
                             totals=totals,main=max(totals,key=totals.get),samples=sum(f['supported'] for f in frames))
    write(out/'moving.json',cases)
    from collections import Counter
    print(Counter(x['main'] for x in cases.values()))
