// ADRs 0132 and 0143. The Platforms screenshot and controls with no cubes or no water.
// node tools/overlap-check.mjs URL [rings scene dry many queued]
import { writeFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const cases = ['rings', 'scene', 'dry', 'many', 'queued', 'bridge', 'pivot', 'crossing', 'queued-bridge', 'pin-turn', 'thin', 'eccentric'];
  const scenes = process.argv.slice(3);
  for (const name of scenes.length ? scenes : cases) {
    assert.ok(cases.includes(name), 'unknown workload');
    const page = await browser.newPage({ ignoreHTTPSErrors: true });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => {
      if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text())) errors.push(m.text());
    });
    const url = new URL('?overlap-check', base).href;
    await page.route(url, r => r.fulfill({ contentType: 'text/html', body: '<canvas></canvas>' }));
    await page.goto(url);
    const result = await page.evaluate(run, { base: base.href, name, settle:process.env.SETTLE==='1' });
    const { samples, pressure } = result;
    if (process.env.FRAMES && result.frames) {
      for(const [key,img] of Object.entries(result.frames)){
        await writeFile(process.env.FRAMES+'-'+name+'-'+key+'.png',Buffer.from(img.split(',')[1],'base64'));
      }
    }
    if (name==='many') console.log('ledge',JSON.stringify(samples.map(({tick,water,ledge,cell,densest,crowded,rms})=>({tick,water,ledge,cell,densest,crowded,rms}))));
    if (process.env.FRAMES) await page.locator('canvas').screenshot({path:process.env.FRAMES+'-'+name+'.png'});
    const end = samples.at(-1);
    if(result.pool)console.log(name, JSON.stringify({angle:result.angle,wall:result.wall,halo:result.halo,slit:result.slit,dry:result.dry,deck:result.profile[4],rms:samples.map(s=>s.rms)}));
    console.log(name, JSON.stringify({ ...end, peakMps: Math.max(...samples.map(s => s.peakMps)), ruptured: pressure.ruptured_cells }));
    const expected = name === 'queued' ? 60940 : name.startsWith('queued-') ? 24800 : samples[0].water;
    if (name !== 'dry') assert.ok(expected > (result.pool ? 24000 : 50000), 'the pool must be filled');
    for (const row of samples) {
      assert.equal(row.water, expected, 'water lost under a stamp or during settling');
      assert.ok(row.peakMps < 12, 'unforced pressure spike');
    }
    if (result.pool) {
      assert.ok(result.wall<120, 'water has overwritten a wall pixel');
      if(name==='crossing'){
        assert.ok(result.halo<18, 'bright water halo underneath submerged ring');
        assert.equal(result.slit,0,'unfilled row between support and pool at ring');
        assert.equal(result.dry,0,'dry wood visible at the junction');
      }
      if (['bridge','pivot','queued-bridge','pin-turn','crossing'].includes(name)) {
        assert.ok(result.profile[4][0] < 152 && result.profile[4][2] > 67, 'submerged beam shows dry wood');
        assert.ok(result.profile[2][2]>70 && result.profile[6][2]>70, 'black stripe at pressure face');
      }
      assert.ok(end.top > 104 && end.top < 121, 'displaced liquid level outside the expected range');
      assert.ok(end.rms < 0.15 && end.densest < 24 && end.spin < 0.3, 'late energy or compression at support');
      if (name==='pivot') assert.ok(end.rms < 0.02 && end.spin < 0.02, 'symmetric hinge failed to settle');
    }
    if (name==='many') {
      console.log('shelf highlights',result.highlights);
      assert.equal(end.water,60940,'original inventory');
      if(process.env.SETTLE==='1')assert.ok(end.tick>=1045&&end.rms<.02,'late motion after an extra nine seconds');
      assert.ok(samples.slice(1).every(r=>r.ledge.max<=8),'liquid entering pressure-closed shelf');
      assert.ok(end.densest<=16 && end.crowded<=32,'persistent pressure pocket');
      assert.ok(result.highlights<12,'light shafts through submerged wood');
    }
    assert.equal(pressure.ruptured_cells, 0, 'placing a wall over a pool overpressurised the ring');
    // Four particles normally fill a pressure cell. Measure the tail as well
    // as total count, so a pile hidden inside a rim fails even at full mass.
    assert.ok(end.crowded < expected * 0.01 + 1 && end.densest < 160, 'water is concentrating at a wall');
    assert.ok(end.p99Mps < 0.5, 'water failed to settle');
    assert.ok(end.centrePx < 0.05 && end.rimPx < 0.18, 'a resting chamber keeps rattling');
    assert.deepEqual(errors, []);
    await page.close();
  }
} finally {
  await browser.close();
}

async function run({ base, name, settle }) {
  const mod = await import(new URL('viewer/gpu/jp_webgpu.js', base).href);
  const { layPlayground } = await import(new URL('viewer/playgrounds.js', base).href);
  await mod.default();
  const canvas = document.querySelector('canvas');
  const pool=['bridge','pivot','crossing','queued-bridge','pin-turn','thin','eccentric'].includes(name);
  const [w, h] = pool?[256,176]:[480, 204];
  canvas.width = w;
  canvas.height = h;
  let queue;
  const submit = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function (...args) {
    queue = this;
    return submit.apply(this, args);
  };
  const s = 0.0375;
  const v = await mod.GpuView.create_sandbox(canvas, w - 8, h - 4, s, s, 115000);
  v.game_world(w, h);
  const ids = Object.fromEntries(JSON.parse(v.materials()).map(m => [m.name, m.id]));
  const cube = name === 'scene' || name === 'dry';
  const wet = name !== 'dry';
  const samples = [];
  let last, shift = 0, wobble = 0, peak = 0, spin = 0;
  async function tick(n) {
    for (let i = 0; i < n; i++) {
      v.sense();
      v.step(0, 0, false, false, 0, 0, 0, 0);
      let timer;
      try {
        await Promise.race([queue.onSubmittedWorkDone(), new Promise((_, reject) => {
          timer = setTimeout(() => reject(Error('GPU stalled')), 1500);
        })]);
      } finally {
        clearTimeout(timer);
      }
      const st = [...v.gelatin_state()];
      if(pool)spin = Math.max(spin,Math.abs(v.mounts()[5]||0));
      if (st[0] !== 0 || st.length !== (cube ? 46 : 2)) throw Error('chamber burst or disappeared');
      peak = Math.max(peak, v.vmax(), v.body_speed());
      if (!(peak < 32 && v.substeps() < 24 && st.every(Number.isFinite)) || v.failed()) throw Error(JSON.stringify({ name, i, peak, failure: v.failed() }));
      if (last && last.length === st.length) {
        for (let j = 2; j < st.length; j += 22) {
          const delta = k => Math.hypot(st[k] - last[k], st[k + 1] - last[k + 1]);
          shift = Math.max(shift, delta(j));
          for (let k = j + 6; k < j + 22; k += 2) wobble = Math.max(wobble, delta(k));
        }
      }
      last = st;
    }
    const p = v.copy(), speeds = [];
    const bins = new Uint32Array(w * h / 4);
    let crowded = 0, densest = 0, square = 0, cell;
    const heights = new Float32Array(w);
    for (let i = 0; i < p.length; i += 5) {
      if (p[i + 4] !== ids.water) continue;
      speeds.push(Math.hypot(p[i + 2], p[i + 3]));
      square+=p[i+2]**2+p[i+3]**2;
      const col=Math.floor(p[i]);
      heights[col]=Math.max(heights[col],p[i+1]);
      const k = Math.floor(p[i] / 2) + (w / 2) * Math.floor(p[i + 1] / 2);
      if (++bins[k] > 8) crowded++;
      if(bins[k]>densest){densest=bins[k];cell=[2*(k%(w/2)),2*Math.floor(k/(w/2))];}
    }
    speeds.sort((a, b) => a - b);
    const round = x => Math.round((x ?? 0) * 1000) / 1000;
    // The 5 px shelf ends on row 72. Each pressure cell along that
    // edge has one open row, but no pressure outlet inside the cell.
    const ledge=name==='many' ? bins.slice(36*w/2+31,36*w/2+121) : null;
    samples.push({
      ...(ledge?{ledge:{max:Math.max(...ledge),total:ledge.reduce((sum,n)=>sum+n,0),at192:ledge[65]}}:{}),
      tick: v.copy_tick(), water: speeds.length, crowded, densest, cell, p99Mps: round(speeds[Math.floor(speeds.length * 0.99)]),
      rms: round(Math.sqrt(square/Math.max(1,speeds.length))), top: round(heights.sort()[w>>1]), spin: round(spin),
      peakMps: round(peak), centrePx: round(shift), rimPx: round(wobble),
    });
    spin = peak = shift = wobble = 0;
  }
  if (pool) {
    v.set_lighting(false);
    v.paint(ids.water,4,4,252,104);
    if(name!=='queued-bridge')await tick(40);
    const pivot=['pivot','pin-turn','thin','eccentric'].includes(name);
    if(v.platform(44,57,168,name==='thin'?5:10,ids.wood,!pivot)==null)throw Error('bridge refused');
    if(pivot&&v.workshop_place(2,name==='eccentric'?103:128,name==='thin'?59:62,0,1)==null)throw Error('pivot refused');
    if(name==='crossing'&&!v.paint_vessel_world(0,ids.concrete,128,76,43,5))throw Error('ring refused');
    if(name==='pin-turn'){
      await tick(12);
      if(v.workshop_place(1,128,62,0,1)==null)throw Error('pin refused');
    }
    for(const n of [8,60,120,120])await tick(n);
    if(name==='eccentric'){
      for(let i=0;i<6;i++)await tick(180);
    }
    v.present();
    const f=document.createElement('canvas');f.width=w;f.height=h;
    const ctx=f.getContext('2d');ctx.drawImage(canvas,0,0);
    await queue.onSubmittedWorkDone();
    const pixels=ctx.getImageData(0,0,w,h).data;
    const rgb=(x,y)=>{const i=4*((h-1-y)*w+x);return [...pixels.subarray(i,i+3)];};
    const profile=[54,55,56,57,60,66,67,68].map(y=>rgb(128,y));
    const wall=Math.max(...Array.from({length:90},(_,i)=>Math.max(rgb(3,10+i)[2],rgb(w-4,10+i)[2])));
    const halo=rgb(128,23)[2]-rgb(60,23)[2];
    const slit=Array.from({length:166},(_,i)=>rgb(45+i,56)).filter(col=>Math.max(...col)<48).length;
    let dry=0;
    for(let y=57;y<67;y++)for(let x=45;x<211;x++){
      const [r,,b]=rgb(x,y);
      if(r-b>60)dry++;
    }
    return {wall,halo,slit,dry,profile,angle:v.mounts()[4],samples,pressure:JSON.parse(v.vessels_info()),pool};
  }
  layPlayground('@platforms', v, w, h, 4);
  if (cube) {
    for (const [x, y] of [[174, 129], [352, 85]]) {
      if (v.spawn_gelatin_sized(x, y, ids.honey, 1) == null) throw Error('placement refused');
    }
  }
  if (wet) v.paint(ids.water, 4, 4, w - 4, 150);
  if (name !== 'queued') await tick(32);
  const ring = (x, y, r, wall) => {
    if (!v.paint_vessel_world(0, ids.concrete, x, y, r, wall)) throw Error('empty stamp');
  };
  ring(289, 131, 60, 5);
  if (!cube) ring(226, 89, 54, 6);
  if (name === 'many') {
    for (const [x, y, r] of [[105, 72, 49], [151, 66, 48], [343, 91, 46], [360, 82, 41], [158, 111, 59]]) ring(x, y, r, 4);
    v.paint(ids.wood, 62, 68, 242, 73);
    v.paint(ids.wood, 265, 61, 399, 67);
  }
  const frames={};
  for (const n of [5, 30, 80, 120, 120, 120,...(settle&&name==='many'?[180,180,180]:[])]) {
    await tick(n);
    if(name==='many'){
      v.present();
      const stamp=document.createElement('canvas');
      stamp.width=w;stamp.height=h;
      stamp.getContext('2d').drawImage(canvas,0,0);
      frames[samples.at(-1).tick]=stamp.toDataURL();
    }
  }
  v.present();
  const frame=document.createElement('canvas');
  frame.width=w;frame.height=h;
  const ctx=frame.getContext('2d');
  ctx.drawImage(canvas,0,0);
  const pixels=ctx.getImageData(0,0,w,h).data;
  if(!pixels.some((value,i)=>i%4===2 && value>50 && value<250))throw Error('empty overlap frame');
  await queue.onSubmittedWorkDone();
  // The right underwater shelf lies between dark water and the rim.
  // Count blue shafts on its two faces, excluding grey concrete and wood.
  let highlights=0;
  if(name==='many'){
    for(let y=132;y<155;y++)for(let x=265;x<399;x++){
      const k=4*(w*y+x);
      if(pixels[k+2]>86 && pixels[k+2]-pixels[k]>30)highlights++;
    }
  }
  return { samples, pressure: JSON.parse(v.vessels_info()), frames, highlights };
}
