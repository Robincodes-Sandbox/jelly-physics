// ADR 0138. One bed and one centred impact per device.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const cases = ['stand','soil','sand','water','lava','pool-water','pool-lava','sheet','heavy','release-2x'];
  const scenes = process.argv.slice(3);
  const results={};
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
    const {initial,count,trace,crest,cover}=result;
    if(['stand','sand','soil'].includes(name)){
      assert.equal(count,initial);
      const last=trace.at(-1);
      assert.ok(Math.abs(last-trace.at(-5))<0.75,'creep after settling');
      if(name==='stand')assert.ok(Math.abs(last)<1.5);
      if(name==='soil')assert.ok(last>0 && last<5,'steel should leave a shallow dent');
    }
    if(name==='release-2x'){
      assert.ok(Math.abs(trace[5])<3 && trace.at(-1)>40,'removed support should release the player');
    }
    if(name==='heavy')assert.ok(trace.at(-1)>1 && trace.at(-1)<48);
    if(name==='water')assert.ok(crest>8 && crest<60);
    if(name==='lava')assert.ok(crest>0 && crest<10);
    if(name==='pool-lava')assert.equal(cover,1);
    if(name==='pool-water')assert.ok(cover>0 && cover<1);
    if(result.view){
      if(process.env.FRAMES)await page.locator('canvas').screenshot({path:process.env.FRAMES+'-'+name+'.png'});
    }
    assert.deepEqual(errors, []);
    await page.close();
  }
  if(results.sand && results.soil)assert.ok(results.soil.trace.at(-1)<results.sand.trace.at(-1));
  if(results.water && results.lava)assert.ok(results.water.crest>results.lava.crest*2);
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
  if(name.startsWith('pool-')||name==='sheet'){
    const mat=ids[name.split('-')[1]||'water'];
    canvas.style.cssText='width:1152px;height:848px;image-rendering:pixelated';
    v.paint(ids.rock,4,4,284,50);
    if(v.spawn_runner(98,68)==null)throw Error('spawn');
    v.set_lighting(false);
    if(name==='sheet')v.paint(mat,91,97,104,164);
    else {
      // The whole sprite and the lower two thirds of a sand column, beside a dry closed box.
      v.paint(mat,4,50,148,96);
      v.paint(ids.sand,148,50,178,115);
      v.paint(mat,178,50,199,96);
      v.paint(ids.rock,199,50,202,84);
      v.paint(ids.rock,225,50,228,84);
      v.paint(ids.rock,202,81,225,84);
      v.paint(mat,199,84,228,96);
      v.paint(mat,228,50,284,96);
    }
    const ticks=name==='sheet'?38:6;
    for(let i=0;i<ticks;i++){
      v.sense();v.step(0,0,false,false,0,0,0,0);
      await drain();
      if(!(v.vmax()<30 && v.substeps()<v.substep_cap())||v.failed())throw Error('unsafe step');
    }
    v.present();
    await drain();
    return {view:true,at:[...v.runner_state().slice(0,7)],cover:Math.max(...v.runner_cover())};
  }
  const player=name==='stand'||name==='release-2x';
  const bed=player||name==='heavy'?'soil':name;
  const pool=bed==='water'||bed==='lava';
  const top=(pool?84:52)*d;
  v.paint(ids[bed],4*d,4*d,w-4*d,top);
  let peak=0,crest=0,far=0,maxK=0,late=0,initial=0;
  const trace=[];
  for(let tick=-20;tick<=180;tick++){
    if(tick===0){
      if(player){
        if(v.spawn_runner(144*d,top+22*d)==null)throw Error('spawn');
      }else if(pool)v.paint(ids.sand,134,top+24,154,top+44);
      else if(v.platform(128,top+54,32,name==='heavy'?24:12,ids.steel,false)==null)throw Error('placement');
    }
    if(tick===80 && name==='release-2x')v.erase(80*d,4*d,208*d,top+1);
    v.sense();
    v.step(0,0,false,false,0,0,0,0);
    await drain();
    peak=Math.max(peak,v.body_speed(),v.vmax());
    if(!(peak<30 && v.substeps()<v.substep_cap())||v.failed())throw Error('unsafe step '+tick+' '+peak);
    if(tick===-1)initial=v.copy().length/5;
    if(tick<0 || tick%3)continue;
    if(pool){
      const copy=v.copy();
      let k=0;
      for(let i=0;i<copy.length;i+=5){
        if(copy[i+4]!==ids[bed])continue;
        const off=Math.abs(copy[i]-144);
        crest=Math.max(crest,copy[i+1]-top);
        if(off>=45){
          far=Math.max(far,copy[i+1]-top);
          k+=copy[i+2]**2+copy[i+3]**2;
        }
      }
      maxK=Math.max(maxK,k);
      if(tick>=90)late+=k;
      if(tick%30===0)trace.push(+k.toFixed(1));
    }else if(tick%15===0){
      const y=player?v.runner_state()[1]:Number(v.body_trace().split(' ')[3]);
      trace.push(+((top-y)/d).toFixed(2));
    }
  }
  return {peak,initial,count:v.copy().length/5,trace,crest,far,maxK,late};
}
