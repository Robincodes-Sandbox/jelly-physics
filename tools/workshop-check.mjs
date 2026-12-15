// ADR 0134–0135. node tools/workshop-check.mjs URL [runner burial heat pin hammer load block scoop]
// Exercise each scene on its own GPU device and drain every tick.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
try {
  const cases = ['runner','burial','heat','pin','hammer','load','block','scoop','break','save','ride','dense','lift','sidearm','scatter','burst','wet','face','wall','chain','dense-shot','wet-face'];
  const scenes = process.argv.slice(3);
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
    const {samples:s,peak,poses,fx,rock,far,pieces}=result;
    const end=s.at(-1);
    if(result.shot){
      const a=result.shot;
      console.log(name,JSON.stringify({live:a.live,x:Math.round(a.furthest),flashes:a.flashes,wet:a.wet,blasts:a.blasts.length,book:a.book}));
      assert.ok(a.kick<0 && a.flashes===1 && a.book[0]>0 && a.book[0]===a.book[1] && !a.book[2] && !a.book[3]);
      if(name==='wall')assert.ok(a.tip[0]<58 && !a.live && !a.chips);
      else if(name==='wet-face')assert.ok(a.wet && a.furthest>=125 && a.furthest<=127);
      else assert.ok(a.first[4]>0 && a.first[5]>0 && a.first[7]>0);
      if(name==='sidearm') assert.ok(a.live===1 && a.chips>0);
      if(name==='scatter') assert.ok(a.live===9 && a.chips>0 && a.unique===9);
      if(name==='wet') assert.ok(a.wet>0 && a.slowed);
      if(a.first?.[1]===3){
        assert.ok(a.frags>0 && a.stats.player_blasts===1 && a.blasts.length===a.stats.blasts && a.blasts[0][5]===3);
        if(name==='chain')assert.ok(a.stats.c4_blasts>0);
        else assert.equal(a.stats.c4_blasts,0);
        if(name==='face')assert.ok(a.back && a.maxX<183);
      }
    }
    console.log(name, JSON.stringify({peak,end,poses,fx,rock,far,pieces}));
    switch(name){
      case 'runner':
        assert.ok(s[0][9] && s[1][0]>s[0][0]+20 && s[2][1]>s[0][1]+12 && poses.length>=5);
        assert.deepEqual(s.slice(-3).map(row=>row[11]),[1,2,3]);
        assert.ok(fx>=5 && result.seen.length===3);
        break;
      case 'heat': assert.ok(s[1][5]<100 && s[1][6]>0 && end[6]===0 && end[10]>0.2);break;
      case 'burial': assert.ok(end[8] && end[5]<95 && Math.abs(end[0]-76)<4 && end[1]<8);break;
      case 'pin':
        assert.equal(s[0][2],89);assert.equal(s[1].length,2);
        assert.ok(s[1][1]>100 && s[1][0]<15 && !s[2].length && end[1]<15);
        break;
      case 'hammer':assert.ok(end[5]>2 && end[10]<0.25 && !end[11]);break;
      case 'load':assert.ok(s.some(row=>row[9]>.8 && row[10]>.25 && Math.abs(row[5])<2));break;
      case 'block':assert.ok(s[1][10]>s[0][10] && end[11]===1 && end[8]===0);break;
      case 'scoop':assert.ok(rock>80 && far>164 && Math.abs(end[4])<.1 && !end[11]);break;
      case 'break':assert.ok(end[1]===2 && end[11] && pieces>1);break;
      case 'save':assert.ok(end[0]===2 && end[1]===1 && end[2]===3 && end[3]===3 && end[4]===1 && end[5]<0);break;
      case 'dense':assert.ok(end[0]>85 && end[1]>18 && end[2]===2 && end[3]===5 && end[4]>1);break;
      case 'lift':assert.ok(s[0][1]===2 && Math.abs(s[0][4])>.2 && s[1].length===0 && end[0]<66);break;
      case 'ride':assert.ok(s[0][9] && s[0][1]>60 && end[1]<10 && end[9] && end[5]>0);break;
    }
    assert.deepEqual(errors, []);
    await page.close();
  }
} finally {
  await browser.close();
}

async function run({ base, name }) {
  const mod = await import(new URL('viewer/gpu/jp_webgpu.js', base).href);
  await mod.default();
  const canvas = document.querySelector('canvas');
  const d=name.startsWith('dense')?2:1;
  const [w, h] = [288*d, 212*d];
  canvas.width = w;
  canvas.height = h;
  let queue;
  const submit = GPUQueue.prototype.submit;
  GPUQueue.prototype.submit = function (...args) {
    queue = this;
    return submit.apply(this, args);
  };
  const s = d===2?0.015:0.0375;
  const v = await mod.GpuView.create_sandbox(canvas, w - 8*d, h - 4*d, s/d, s, 115000);
  v.game_world(w, h);
  const ids = Object.fromEntries(JSON.parse(v.materials()).map(m => [m.name, m.id]));
  let shot;
  const samples = [], poses = new Set(), seen=new Set();
  const heights=()=>v.body_trace().trim().split('\n').filter(Boolean).map(line=>Number(line.split(' ')[3])).sort((a,b)=>a-b);
  const round = n => Math.round(n*100)/100;
  let peak=0, high=0, rock=0, fx=0, bursts=0, far=0;
  async function step(n) {
    for(let i=0;i<n;i++) {
      v.sense();
      v.step(0,0,false,false,0,0,0,0);
      let timer;
      try {
        await Promise.race([queue.onSubmittedWorkDone(),new Promise((_,reject)=>{
          timer=setTimeout(()=>reject(Error('GPU stalled')),1500);
        })]);
      } finally {clearTimeout(timer);}
      peak=Math.max(peak,v.body_speed(),v.vmax());
      const a=v.runner_state(), m=v.mounts();
      if(!(peak<30 && v.substeps()<v.substep_cap() && a.every(Number.isFinite) && m.every(Number.isFinite))||v.failed()) throw Error(JSON.stringify({name,i,peak,fail:v.failed()}));
      if(a.length) {
        poses.add(a[4]);
        high=Math.max(high,a[1]);
        const dots=v.runner_fx();
        fx=Math.max(fx,dots.length/4);
        for(let i=2;i<dots.length;i+=4)seen.add(dots[i]);
      }
      if(shot){
        const o=v.runner_objects_v1(), ledger=v.runner_ledger_v1();
        if(!o.every(Number.isFinite)||ledger[0]!==ledger[1]||ledger[3]!==0)throw Error('object ledger '+ledger);
        for(let j=0;j<o.length;j+=10){
          if(!(o[j+4]>0 && o[j+7]>=0))throw Error('invalid object');
          if(o[j+1]===0)shot.frags++;
          else {
            if(!shot.first) shot.first=Array.from(o.slice(j,j+10));
            if(o[j+1]===3){
              shot.maxX=Math.max(shot.maxX,o[j+2]);
              if(o[j+5]<0)shot.back=true;
            }
            if(o[j+1]===1 && o[j+5]<shot.first[5])shot.slowed=true;
          }
        }
        if(!shot.live && o.length)shot.unique=new Set(Array.from({length:o.length/10},(_,i)=>o[i*10])).size;
        shot.live=Math.max(shot.live,o.length/10);
        const paths=v.runner_paths_v1();
        for(let k=2;k<paths.length;k+=8)shot.furthest=Math.max(shot.furthest,paths[k]);
        shot.wet=Math.max(shot.wet,v.runner_wakes_v1().length/3);
        if(v.runner_events_ready()){
          const e=v.take_runner_events_v1();
          for(let k=0;k<e.length;k+=6){
            if(e[k]===7)shot.flashes++;
            if(e[k]===1)shot.chips++;
          }
        }
        if(v.has_explosive_fx()){
          const e=v.take_explosive_fx();
          for(let k=0;k<e.length;k+=6)if(e[k]===1)shot.blasts.push([...e.slice(k,k+6)].map(round));
        }
      }
      if(name==='scoop' && i%4===0) {
        const p=v.copy();
        for(let j=0;j<p.length;j+=5) if(p[j+4]===ids.gravel){
          rock=Math.max(rock,p[j+1]); far=Math.max(far,p[j]); if(p[j]>165) bursts++;
        }
      }
    }
    samples.push([...(v.runner_state().length?v.runner_state():v.mounts())].map(round));
  }
  if(['sidearm','scatter','burst','wet','face','wall','chain','dense-shot','wet-face'].includes(name)){
    const slot=['burst','face','chain','dense-shot'].includes(name)?3:name==='scatter'?2:1;
    const off=name==='wall'?58:255;
    if(v.spawn_runner(47*d,55*d)==null)throw Error('spawn');
    if(name==='wet')v.paint(ids.water,105,4,275,78);
    if(name==='chain')v.paint(ids.c4,219,5,250,21);
    if(name==='wet-face'){
      v.platform(126,5,14,58,ids.wood,true);
      v.paint(ids.water,83,4,123,52);
    }
    if(name==='face')v.platform(182,5,23,58,ids.wood,true);
    v.paint(name==='sidearm' || name==='scatter'?ids.wood:ids.steel,off*d,4*d,(off+8)*d,148*d);
    await step(d===2?70:55);
    shot={maxX:0,furthest:0,live:0,frags:0,flashes:0,chips:0,wet:0,blasts:[]};
    v.runner_input(0,false,false,263*d,21*d,true,slot);
    await step(1);
    const a=v.runner_state();
    shot.kick=a[2]; shot.tip=[a[16],a[17]];
    v.runner_input(0,false,false,263*d,21*d,false,slot);
    await step(slot===3?250:18);
    shot.stats=JSON.parse(v.explosives_stats());
    shot.book=[...v.runner_ledger_v1()];
    v.reset();
    if(v.runner_objects_v1().length||v.runner_paths_v1().length||v.runner_ledger_v1()[0])throw Error('reset kept shots');
  }else if(['runner','burial','heat'].includes(name)){
    if(v.spawn_runner(76,58)==null) throw Error('spawn failed');
    await step(60);
    if(name==='runner'){
      v.runner_input(1,false,false,215,20,false,1);
      await step(42);
      v.runner_input(1,true,false,230,20,false,1);
      // Sample the tap in flight. At 45 ticks even a full jump has landed.
      await step(12);
      for(const slot of [1,2,3]){
        v.runner_input(0,false,false,230,55,true,slot);
        await step(45);
      }
    }else if(name==='burial'){
      v.paint(ids.sand,14,52,139,137);
      await step(90);
      v.runner_input(1,true,false,220,70,false,1);
      await step(120);
    }else{
      v.spark(76,h-23,20);
      await step(60);
      v.paint(ids.water,5,52,158,146);
      await step(110);
    }
  }else if(name==='pin'){
    const id=v.platform(72,102,115,7,ids.wood,false);
    if(id==null) throw Error('platform refused');
    v.workshop_place(1,89,105,1,1);
    v.erase(111,99,117,113);
    await step(100);
    samples.push(heights());
    v.workshop_place(0,89,105,1,1);
    await step(65);
    samples.push(heights());
  }else if(name==='dense'){
    const id=v.workshop_place(5,182*d,54*d,1,1.25);
    if(id==null || v.workshop_place(4,174*d,149*d,-1,1.5)==null || v.spawn_runner(47*d,84*d)==null)throw Error('dense placement');
    v.paint(ids.gravel,129*d,64*d,146*d,73*d);
    await step(46);
    v.set_drive(id,1,1.25,true);
    v.runner_input(1,true,false,100*d,51*d,false,1);
    await step(15);
    const a=v.runner_state(),m=v.mounts();
    samples.push([a[0],a[1],m.length/14,m[1],Math.abs(m[19])]);
    const last=samples.at(-1);
    await step(80);
    samples.push(last);
  }else if(name==='lift'){
    v.paint(ids.wood,84,103,152,110);
    if(v.workshop_place(2,136,106,0,1)==null)throw Error('drawing did not become a pendulum');
    await step(42);
    const m=v.mounts();
    if(v.workshop_place(0,m[2],m[3],0,1)==null) throw Error('unpin failed');
    await step(92);
    samples.push(heights());
  }else if(name==='ride'){
    v.platform(66,72,83,6,ids.wood,true);
    if(v.spawn_runner(99,124)==null) throw Error('spawn failed');
    await step(65);
    if(v.workshop_place(0,80,75,1,1)==null)throw Error('unpin failed');
    await step(160);
  }else if(name==='save'){
    v.platform(56,55,72,7,ids.wood,true);
    v.spawn_runner(95,120);
    v.platform(168,115,62,7,ids.wood,false);
    v.workshop_place(3,195,117,-.6,1.6);
    v.runner_input(0,false,false,100,130,false,3);
    await step(42);
    let bytes;
    for(let i=0;i<60 && !bytes;i++){
      v.request_setup_snapshot();bytes=v.take_setup_snapshot();await new Promise(requestAnimationFrame);
    }
    if(!bytes)throw Error('no snapshot');
    v.reset();
    if(v.runner_state().length||v.mounts().length)throw Error('reset kept player or motor');
    let rejected=false;
    try{ v.load_setup_snapshot(bytes.slice(0,-5)); }catch{rejected=true;}
    if(!rejected)throw Error('truncated workshop record accepted');
    v.load_setup_snapshot(bytes);
    await step(30);
    const m=v.mounts(),a=v.runner_state();
    samples.push([m.length/14,m[1],m[15],a[11],a[9],m[19]]);
  }else{
    const cat=name==='scoop'||name==='break';
    if(name==='break') v.paint(ids.steel,82,60,132,71);
    if(name==='block') v.paint(ids.concrete,155,112,220,134);
    const y=cat?43:90;
    const id=v.workshop_place(cat?5:4,144,y,1,1);
    if(id==null) throw Error('machine refused');
    if(name==='load')v.paint(ids.sand,35,109,258,203);
    if(name==='scoop') v.paint(ids.gravel,91,53,108,62);
    await step(65);
    if(cat)v.set_drive(id,1,1,true);
    await step(24); await step(55); await step(90); await step(55);
  }
  return {samples,shot,seen:[...seen],pieces:heights().length,peak:round(peak),high:round(high),poses:[...poses],fx,rock:round(rock),bursts,far};
}
