#!/usr/bin/env python3
"""Export recorded air-fire case frames for review. Run the GPU cases first; this script uses no GPU."""
import json
from pathlib import Path
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
OUT = ROOT / 'public/viewer/fire-depth'
OUT.mkdir(exist_ok=True)
for slug, title, times in [
    ('look_fire-pool_gpu', 'pool-fire', [10, 12, 16, 20]),
    ('look_fire-spread_gpu', 'spreading-fire', [10, 16, 22, 28]),
]:
    src = ROOT / 'public/cases/data'
    data = json.loads((src / f'{slug}.json').read_text())
    sheet = Image.open(src / f'{slug}-look.png').convert('RGB')
    fw, fh, cols = [data['frames'][k] for k in ('w', 'h', 'cols')]
    frames = []
    for t in times:
        n = min(range(len(data['t'])), key=lambda k: abs(data['t'][k] - t))
        x, y = (n % cols) * fw, (n // cols) * fh
        pic = sheet.crop((x, y, x + fw, y + fh)).resize((fw * 6, fh * 6), Image.Resampling.NEAREST)
        pic.save(OUT / f'{title}-{t}s.png')
        labelled = Image.new('RGB', (pic.width, pic.height + 24), (20, 21, 24))
        labelled.paste(pic, (0, 24))
        ImageDraw.Draw(labelled).text((6, 6), f'{t} s', fill=(225, 225, 225))
        frames.append(labelled)
    strip = Image.new('RGB', (sum(p.width for p in frames), max(p.height for p in frames)), (20, 21, 24))
    x = 0
    for pic in frames:
        strip.paste(pic, (x, 0))
        x += pic.width
    strip.save(OUT / f'{title}-strip.png')
    print(OUT / f'{title}-strip.png')

# The gallery quotes the recorded verdicts, rather than maintaining another copy of its results.
from string import Template
src = ROOT / 'public/cases/data'
def reading(slug):
    return json.loads((src / f'{slug}.json').read_text())
def value(case, series, reduce):
    return next(e['value'] for e in case['expect'] if e['series'] == series and e['reduce'] == reduce)
pool, spread = [reading(s) for s in ['look_fire-pool_gpu', 'look_fire-spread_gpu']]
checks = [pool, spread, reading('look_steam_gpu'), reading('air_pool-fire_gpu'), reading('air_pilot-inert_gpu')]
checks.append(reading('air_pool-fire-keeps-burning_gpu'))
checks.extend(reading(f'fire-width_{m}-{w}_gpu') for m in ['oil','tar'] for w in [1,4,16,64])
checks.extend(reading(f'heat-fire_{n}_gpu') for n in [
    'fire-burns-out','oil-burns','lava-steams-water','deep-pool-holds-its-burn','steam-clears'])
verdict = 'PASS' if all(c['pass'] for c in checks) else 'WRONG'
template = Template('''<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Air fire / recorded cases</title>
<style>body{background:#141518;color:#ddd;font:13px/1.6 ui-monospace,monospace;margin:24px auto;padding:0 20px;max-width:1200px}a{color:#a7c9e6}h1,h2{font-size:16px;font-weight:500}img{max-width:100%;height:auto;border:1px solid #34363b}.wrong{color:#ffb090}code{color:#eee}</style>
<p><a href="../../">viewer</a></p><h1>Air fire / recorded GPU cases / 4 Nov</h1>
<p>Native GPU recordings of the air-combustion path (<code>heat.fire_px_kg=0</code>).
The sandbox still uses its separate pixel-flame renderer. Frames judge the look; recorded series judge physics.</p>
<p class="wrong">Overall: $verdict. Column heat capacity (#167), residual pressure compression (#168),
spread and width failures still need work. The temperature guard stays at 2000 C.</p>
<h2>Pool / 0.12 m wide</h2><p>Baseline: no visible flame. Current mean height: $height m; target 0.12–0.45 m.
Recorded at 10, 12, 16, 20 s. <a href="pool-fire-20s.png">Last still</a>.</p>
<a href="pool-fire-strip.png"><img src="pool-fire-strip.png" alt="Pool fire recorded at four times"></a>
<h2>Spread / 1.8 m pool</h2><p>Baseline maximum width: 0.12 m. Current: $width m; target 0.5–1.8 m.
Recorded at 10, 16, 22, 28 s. <a href="spreading-fire-28s.png">Last still</a>.</p>
<a href="spreading-fire-strip.png"><img src="spreading-fire-strip.png" alt="Spreading fire recorded at four times"></a>
''')
(OUT / 'index.html').write_text(template.substitute(verdict=verdict,
    height=f"{value(pool, 'height', 'mean'):.3f}", width=f"{value(spread, 'width', 'max'):.3f}"))
