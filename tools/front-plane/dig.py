"""Compare the two-stage undercut on an archived and current viewer (#480)."""
import sys
from pathlib import Path
from shutil import copyfile
from review import read, write, root

out = root/'dig'
out.mkdir(exist_ok=True)

def extract(folder, stage, quality):
    key = f'undercut-{quality}'
    run = read(folder/(key+'.json'))
    assert [s['t'] for s in run['series']] == list(range(1,49))
    # The asynchronous copy trails the displayed frame. Match the
    # copy tick to the scene clock after 12 + 8 warmup frames.
    trace = {tick-20: n for _, tick, n, _ in run['trace']}
    ticks = []
    for s in run['series']:
        p = s['profile']
        spikes = sum((x-y)*(x-z)>0 and min(abs(x-y),abs(x-z))>3
                     for y,x,z in zip(p,p[1:],p[2:]))
        assert spikes == s.get('spikes',spikes)
        ticks.append([s['t'],trace.get(s['t']),s['through'],spikes,s['crater']])
    assert run['summary']['falseFill'] == 0
    for frame in [18,22,23,28,40,49]:
        copyfile(folder/f'{key}-{frame}.png',out/f'{stage}-{quality}-{frame}.png')
    return dict(peakHoles=max(t[2] for t in ticks),
                framesWithHoles=sum(t[2]>0 for t in ticks),
                spikes=sum(t[3] for t in ticks),
                falseFill=run['summary']['falseFill'], ticks=ticks)

result = dict(columns=['tick','particles','backgroundPixels','spikes','craterPx'])
for quality in ['low','high']:
    before = extract(Path(sys.argv[1]),'before',quality)
    after = extract(Path(sys.argv[2]),'after',quality)
    assert before['peakHoles'] and before['spikes']
    assert not (after['peakHoles'] or after['spikes'])
    assert all(a[1]==b[1] for a,b in zip(before['ticks'],after['ticks']))
    assert all(t[1] is not None for t in after['ticks'][:46])
    assert after['ticks'][22][1] < after['ticks'][21][1]
    result[quality] = dict(before=before,after=after)
write(out/'series.json',result)
