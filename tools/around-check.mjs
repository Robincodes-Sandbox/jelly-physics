// ADR 0139. Release a shallow bank below the shoulder, with a sealed control.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const cases = ['wall','runner','cube','sand','pour','shallow','deep','wet','dig','runner-2x'];
  const scenes = process.argv.slice(3);
  const results = {};
  for (const name of scenes.length ? scenes : cases) {
    assert.ok(cases.includes(name), 'unknown workload');
    const page = await browser.newPage({ ignoreHTTPSErrors: true });
    const errors = [];
    page.on('pageerror', e => errors.push(e.message));
    page.on('console', m => {
      if (/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text())) errors.push(m.text());
    });
    const url = new URL('?workshop-check', base).href;
    await page.route(url, r => r.fulfill({ contentType: 'text/html', body: '<canvas></canvas>' }));
    await page.goto(url);
    const result = await page.evaluate(run, { base: base.href, name });
    results[name]=result;
    console.log(name,JSON.stringify(result));
    if (process.env.FRAMES) await page.locator('canvas').screenshot({path:process.env.FRAMES+'-'+name+'.png'});
    assert.deepEqual(errors, []);
    await page.close();
  }
  for (const [name, r] of Object.entries(results)) {
    if (name !== 'wet' && name !== 'dig') assert.equal(r.count, r.initial);
    if (name === 'wall') {
      assert.equal(r.initial, 2794);
      assert.equal(r.past, 0);
    }
    if (name === 'runner' || name === 'cube' || name === 'runner-2x') {
      assert.equal(r.initial, name==='cube'?2486:name==='runner-2x'?11176:2794);
      assert.ok(r.crest < 64, 'water overtopped the body');
      assert.ok(r.trace[8][2] > 0, 'no flow by four seconds');
      assert.ok(r.past > 0.15*r.count, name+' still dams water');
    }
    if (name === 'sand' || name === 'pour') {
      assert.ok(r.mostInside >= 5, 'sand cannot get around the player');
    }
    if (name === 'dig') {
      assert.ok(r.wasTrapped && !r.trapped && r.head < 0.1 && r.count < r.initial);
    }
    if (name === 'shallow') assert.ok(r.boots > 0.8 && r.head < 0.1);
    if (name === 'deep' || name === 'wet') assert.ok(r.head > 0.9);
  }
} finally {
  await browser.close();
}

async function run({ base, name }) {
  const mod = await import(new URL('viewer/gpu/jp_webgpu.js', base).href);
  await mod.default();
  const canvas = document.querySelector('canvas');
  const d=name.endsWith('-2x')?2:1;
  const [w,h]=[288*d,212*d];
  canvas.width = w;
  canvas.height = h;
  let queue;
  const submit = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function (...args) {
    queue = this;
    return submit.apply(this, args);
  };
  async function drain(){
    let timer;
    try {
      await Promise.race([queue.onSubmittedWorkDone(),new Promise((_,reject)=>{
        timer=setTimeout(()=>reject(Error('GPU stalled')),1500);
      })]);
    } finally {clearTimeout(timer);}
  }
  const s=d===2?0.015:0.0375;
  const v = await mod.GpuView.create_sandbox(canvas, w - 8*d, h - 4*d, s/d, s, 115000);
  v.game_world(w, h);
  const ids = Object.fromEntries(JSON.parse(v.materials()).map(m => [m.name, m.id]));
  canvas.style.cssText='width:1152px;height:848px;image-rendering:pixelated';
  const cube=name==='cube', wall=name==='wall';
  const buried=['shallow','deep','wet','dig'].includes(name);
  const trace=[];
  const paint=(m,x,y,r,t)=>v.paint(ids[m],x*d,y*d,r*d,t*d);
  paint('rock',4,4,284,30);
  v.set_lighting(false);
  const id=wall?v.platform(137,30,14,50,ids.steel,true)
    :cube?v.spawn_gelatin(144,55,ids.honey):v.spawn_runner(144*d,48*d);
  if(id==null)throw Error('placement');
  let initial=0, count=0, past=0, inside=0, peak=0, crest=0, mostInside=0;
  let wasTrapped=false;
  const duration = cube || name==='runner' ? 720 : 240;
  for(let tick=-15;tick<=duration;tick++){
    if(tick===0){
      if(buried){
        if(name==='wet')paint('water',4,30,284,42);
        const bottom=name==='wet'?43:30, top=name==='shallow'?51:88;
        paint('sand',4,bottom,131,top);
        paint('sand',157,bottom,284,top);
        if(name!=='shallow')paint('sand',131,69,157,top);
      }else if(name==='pour'){
        paint('sand',108,66,140,111);
      }else{
        paint(name==='sand'?'sand':'water',4,30,cube?117:131,name==='sand'?63:52);
      }
    }
    if(name==='dig' && tick===120){
      wasTrapped=!!v.runner_state()[8] && v.runner_cover()[40]>0.9;
      // Remove the banks and the cap, keeping the eraser clear of the sprite.
      v.erase(20,30,130,120);
      v.erase(158,30,268,120);
      v.erase(130,68,158,120);
    }
    v.sense();
    v.step(0,0,false,false,0,0,0,0);
    await drain();
    peak=Math.max(peak,v.vmax(),v.body_speed());
    if(!(peak<30 && v.substeps()<v.substep_cap())||v.failed())throw Error('unsafe step '+tick+' '+peak);
    if(tick<0 || tick%5)continue;
    const q=v.copy();
    const [x,y]=wall?[144,30]:cube?v.gelatin_state().slice(2,4):v.runner_state();
    if(cube && (v.gelatin_state()[0] || !x))throw Error('rupture');
    count=q.length/5;
    if(!Number.isFinite(x+y) || !q.every(Number.isFinite))throw Error('non-finite pose or particle');
    if(!initial)initial=count;
    // Wet grains can hold units in their pores, counted in gpu_flatland.
    if(name!=='wet' && !(name==='dig' && tick>=120) && count!==initial)throw Error('particle count changed at '+tick);
    past=inside=0;
    for(let k=0;k<q.length;k+=5){
      if(q[k]>Math.max(x,144*d)+(cube?26:13)*d)past++;
      if(Math.abs(q[k]-x)<4*d && q[k+1]>31*d && q[k+1]<56*d)inside++;
      crest=Math.max(crest,q[k+1]/d);
    }
    mostInside=Math.max(mostInside,inside);
    if(tick%30===0)trace.push([+x.toFixed(1),+y.toFixed(1),past,inside]);
  }
  v.present();
  await drain();
  const cover=v.runner_cover();
  const mean=i=>cover.slice(i,i+5).reduce((a,b)=>a+b,0)/5;
  return {wasTrapped,trapped:!!v.runner_state()[8],peak,initial,count,past,inside,mostInside,crest,trace,boots:mean(15),head:mean(39)};
}
