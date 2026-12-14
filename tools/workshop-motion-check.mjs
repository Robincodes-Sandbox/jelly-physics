// ADR 0141. Replay the mixed bank, slow waves, chamber and player at fixed ticks.
import { createRequire } from 'node:module';
import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const { chromium }=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base=new URL(process.argv[2]??'https://pixel-game-4.projects.localhost/b/feat-rendering/').href;
const out=process.argv[3]??'target/workshop-motion';
const selected=process.argv.slice(4);
const cases=selected.length?selected:['bed','bed-2x','waves','slit','cube','flooded','speck','swim','swim-2x','hose','auto'];
await mkdir(out,{recursive:true});
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const failures=[],report=[];
try{
  for(const name of cases){
    const tab=await browser.newPage({ignoreHTTPSErrors:true});
    tab.on('pageerror',e=>failures.push(e.message));
    tab.on('console',m=>{if(m.type()==='error'||/rust panic|device lost|\[Invalid /i.test(m.text()))failures.push(m.text().slice(0,500));});
    const url=new URL('?motion-check',base).href;
    await tab.route(url,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
    await tab.goto(url);
    const {frames,bad,...data}=await tab.evaluate(measure,{base,name});
    for(const [k,v] of Object.entries(frames))await writeFile(join(out,name+'-'+k+'.png'),Buffer.from(v.split(',')[1],'base64'));
    failures.push(...bad.map(why=>name+' '+why));report.push({name,bad,...data});
    console.log(name,bad.length?'FAIL':'OK',JSON.stringify(data),bad.join(', '));
    await tab.close();
  }
}catch(error){console.error(failures.slice(0,2));throw error;}finally{await browser.close();}
await writeFile(join(out,'motion.json'),JSON.stringify({report,failures},null,2)+'\n');
if(failures.length)throw Error(failures.join('\n'));

async function measure({base,name}){
  const mod=await import(new URL('viewer/gpu/jp_webgpu.js',base));
  await mod.default();
  const c=document.querySelector('canvas'),d=name.endsWith('2x')?2:1;
  const w=c.width=240*d,h=c.height=156*d,s=0.015;
  let queue;
  const submit=GPUQueue.prototype.submit;
  GPUQueue.prototype.submit=function(...args){queue=this;return submit.apply(this,args);};
  const v=await mod.GpuView.create_sandbox(c,232,152,s/d,s,37000*d*d);
  v.game_world(w,h);
  for(const id of ['slots','runner-material','play-toggle','runner-hud','joint-hud','work-player','work-light','hp','hp-fill','work-speed','work-power','launch','joint-close']){
    const el=document.createElement(id==='runner-material'?'select':'div');el.id=id;document.body.append(el);
  }
  const workshop=await import(new URL('viewer/workshop.js',base));
  workshop.install(v,c,w,h,0,0,d);
  const overlay=document.querySelector('canvas.workshop');
  v.clear_air(true);v.set_lighting(false);v.set_smoothing_rule(0);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  const rect=(m,x,y,r,t)=>v.paint(ids[m],x*d,y*d,r*d,t*d);
  const frames={},bad=[],data={};
  const ok=(condition,why)=>{if(!condition)bad.push(why);};
  let peak=0,firstMs=0,firstDrain=0,laterMs=0;
  const num=x=>+x.toFixed(4);
  async function step(){
    const start=performance.now();
    v.sense();v.step(0,0,false,false,0,0,0,0);
    const submitted=performance.now();
    let timer;
    try{
      await Promise.race([queue.onSubmittedWorkDone(),new Promise((_,reject)=>{
        timer=setTimeout(()=>reject(Error('GPU stalled at tick '+v.ticks())),1500);
      })]);
    }finally{clearTimeout(timer);}
    const elapsed=performance.now()-start;
    if(!firstMs){firstMs=elapsed;firstDrain=performance.now()-submitted;}else laterMs=Math.max(laterMs,elapsed);
    peak=Math.max(peak,v.vmax(),v.body_speed());
    if(!(peak<30 && v.substeps()<v.substep_cap())||v.failed())throw Error('unsafe step '+[v.ticks(),peak,v.substeps(),v.failed()].join(' '));
  }
  function capture(key){
    v.present();
    const f=document.createElement('canvas');f.width=w;f.height=h;
    const ctx=f.getContext('2d');
    ctx.drawImage(c,0,0);
    workshop.draw();ctx.drawImage(overlay,0,0);
    frames[key]=f.toDataURL();
    return ctx.getImageData(0,0,w,h).data;
  }
  rect('rock',4,4,236,16);
  if(name.startsWith('bed')){
    v.set_hold_matter(true);
    rect('sand',4,16,236,76);
    for(let t=0;t<4;t++)await step();
    const dry=capture('dry');
    rect('water',4,76,236,110);
    for(let t=0;t<4;t++)await step();
    const wet=capture('wet');
    let deep=0,rim=0,longest=0;
    for(let x=16*d;x<224*d;x++){
      let run=0;
      for(let y=16*d;y<76*d;y++){
        const i=((h-1-y)*w+x)*4;
        const tinted=wet[i+2]-dry[i+2]>8 && dry[i]-wet[i]>8;
        if(tinted && y<54*d)deep++;
        if(tinted && y>=72*d)rim++;
        run=tinted?run+1:0;longest=Math.max(longest,run);
      }
    }
    Object.assign(data,{deep,rim,longest});
    ok(!deep && longest<=20*d,'through-bed streaks');ok(rim>360*d*d,'lost water tint');
  }else if(name==='slit'){
    if(v.spawn_gelatin(120,72,ids.lava)==null)throw Error('cube placement');
    v.set_hold_matter(true);
    await step();
    const air=capture('dry');
    rect('water',4,16,96,69);rect('water',4,69,91,72);rect('water',4,72,96,117);
    rect('water',144,16,236,117);
    for(let t=0;t<4;t++)await step();
    const water=capture('wet');
    let missed=0;
    for(let y=61;y<81;y++)for(let x=106;x<134;x++){
      const i=((h-1-y)*w+x)*4;
      if(air[i]-water[i]<10)missed++;
    }
    data.missed=missed;
    ok(missed===0,'missing foreground across chamber');
  }else if(name==='waves'){
    rect('water',4,16,126,62);rect('water',126,16,236,38);
    const trace=[];
    for(let t=1;t<=420;t++){
      await step();
      if(t%30)continue;
      const p=v.copy();let e=0;
      for(let i=0;i<p.length;i+=5)e+=p[i+2]**2+p[i+3]**2;
      const rms=Math.sqrt(e/(p.length/5));
      trace.push(num(rms));ok(p.length/5===8032,'lost water');
      if(t===90||t===420)capture(t);
    }
    data.trace=trace;
    ok(trace[0]>0.25 && Math.max(...trace.slice(-3))<0.12,'wave decay');
  }else if(name==='cube'||name==='flooded'){
    rect('water',4,16,120,88);rect('sand',120,16,157,38);
    if(v.spawn_gelatin(176,78,ids.lava)==null)throw Error('cube placement');
    if(name==='flooded'){
      rect('water',120,38,150,132);rect('water',202,16,236,132);rect('sand',150,106,202,122);
    }
    let last,maxHop=0,least=1,late=0,travel=0;
    const waterRms=[];
    for(let t=0;t<480;t++){
      await step();
      const a=v.gelatin_state();
      if(a.length<9){bad.push('unexpected rupture');break;}
      least=Math.min(least,a[4]/a[5]);
      if(last){
        const hop=Math.hypot(last[2]-a[2],last[3]-a[3]);
        maxHop=Math.max(maxHop,hop);
        if(t>=360){late=Math.max(late,hop);travel+=hop;}
      }
      last=a;
      if(t===90||t===479)capture(t);
      if(t%60===59){
        const p=v.copy();
        let total=0,count=0;
        for(let j=0;j<p.length;j+=5)if(p[j+4]===ids.water){
          total+=p[j+2]**2+p[j+3]**2;count++;
        }
        waterRms.push(num(Math.sqrt(total/count)));
      }
    }
    Object.assign(data,{waterRms,maxHop:num(maxHop),least:num(least),late:num(late),travel:num(travel)});
    ok(least>0.75 && maxHop<7 && late<0.35,'chamber motion');
    if(name==='flooded')ok(waterRms.length===8 && Math.max(...waterRms.slice(-3))<0.2,'late water surge');
  }else{
    const swim=name.startsWith('swim');
    if(name==='speck'){rect('rock',114,55,115,56);rect('rock',148,31,149,32);}
    if(v.spawn_runner(120*d,(swim?42:89)*d)==null)throw Error('placement');
    if(swim)rect('water',4,16,236,98);
    let apex=-1,moving=0,wet=0,shots=0,stands=0;
    for(let t=0;t<(swim?170:120);t++){
      const held=t>=20 && t<105;
      const slot=name==='hose'?5:name==='auto'?4:1;
      if(name==='hose')v.runner_hose(t<60?ids.water:ids.sand);
      v.runner_swim(swim && held);
      v.runner_input(name==='speck' && t>60?1:0,swim && t===20,false,216*d,42*d,slot>1 && held,slot);
      await step();
      const a=v.runner_state();
      if(!a.length)throw Error('unexpected exit');
      if(t>18){apex=Math.max(apex,a[1]/d);moving=Math.max(moving,a[3]);wet=Math.max(wet,a[10]);}
      if(a[9] && a[1]/d>30)stands++;
      if(name==='auto' && v.runner_events_ready()){
        const events=v.take_runner_events_v1();
        for(let i=0;i<events.length;i+=6)if(events[i]===7)shots++;
      }
      if(t===55||t===98||(swim && (t===30 || t===46 || t===61))){
        const pixels=capture(t);
        if(swim && t===46){
          let seam=0;
          for(const y of [32*d,Math.floor(a[1])-5*d]){
            const start=((h-1-y)*w+88*d)*4;
            for(let i=start;i<start+64*d*4;i+=4)seam=Math.max(seam,Math.abs(pixels[i+1]-pixels[i+5]));
          }
          data.seam=seam;
          ok(seam<=4,'sharp shaft under swimmer');
        }
      }
    }
    const a=v.runner_state();
    Object.assign(data,{x:num(a[0]/d),y:num(a[1]/d),slot:a[11],apex:num(apex),moving:num(moving),wet:num(wet),stands});
    if(swim)ok(wet>0.35 && apex>101 && apex<154,'swim and breach');
    if(name==='speck')ok(!stands && a[0]>162 && a[1]<18,'speck supports or blocks');
    if(name==='hose'){
      const p=v.copy();let water=0,sand=0;
      for(let i=4;i<p.length;i+=5){if(p[i]===ids.water)water++;if(p[i]===ids.sand)sand++;}
      Object.assign(data,{water,sand});
      ok(a[11]===5 && water>20 && sand>20,'change stream material');
    }
    if(name==='auto'){data.shots=shots;ok(a[11]===4 && shots>8,'repeat action');}
  }
  return {frames,bad,firstMs:num(firstMs),firstDrain:num(firstDrain),laterMs:num(laterMs),peak:num(peak),...data};
}
