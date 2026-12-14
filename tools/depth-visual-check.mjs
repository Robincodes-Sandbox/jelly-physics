// ADR 0140. Real WebGPU pixels and the separate Workshop artwork, at one pixel per sample.
// node tools/depth-visual-check.mjs [viewer URL] [output directory] [case ...]
import { createRequire } from 'node:module';
import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
import { createHash } from 'node:crypto';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base = new URL(process.argv[2] ?? 'https://pixel-game-4.projects.localhost/b/feat-rendering/');
const output = process.argv[3] ?? 'target/depth-visual';
const cases = ['water','water-lit','lava','lava-2x','banks','splash','cube','large','sand','wet','soles','waist','dig'];
const selected = process.argv.slice(4);
await mkdir(output,{recursive:true});
const browser = await chromium.launch({
  channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal'],
});
const results = [];
try {
  for (const name of selected.length ? selected : cases) {
    if (!cases.includes(name)) throw Error('Unknown case '+name);
    const page = await browser.newPage({ignoreHTTPSErrors:true});
    const errors = [];
    page.on('pageerror',e=>errors.push(e.message));
    page.on('console',m=>{if(m.type()==='error'||/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text()))errors.push(m.text());});
    const url = new URL('?depth-probe&light=0',base).href;
    await page.route(url,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
    await page.goto(url);
    const frames = await page.evaluate(replay,{base:base.href,name}).catch(e=>{console.error(errors.slice(0,2));throw e;});
    if (errors.length) throw Error(errors.join('\n'));
    const previous=results.filter(r=>r.name===name).length/frames.length;
    for (const {image,marked,...row} of frames) {
      row.name=name;
      if(previous)row.id+='-'+(previous+1);
      const png = Buffer.from(image.split(',')[1],'base64');
      const sha256 = createHash('sha256').update(png).digest('hex');
      await writeFile(join(output,row.id+'.png'),png);
      await writeFile(join(output,row.id+'-marked.png'),Buffer.from(marked.split(',')[1],'base64'));
      results.push({...row,sha256});
      console.log(row.id,row.errors.length?'FAIL':'OK',JSON.stringify(row.metrics),row.errors.join(', '));
    }
    await page.close();
  }
} finally {
  await browser.close();
}
const failed = results.filter(f=>f.errors.length);
await writeFile(join(output,'summary.json'),JSON.stringify(results,null,2)+'\n');
const figures = results.map(f=>'<article><h2>'+f.id+' · '+(f.errors.length?'FAIL':'OK')+'</h2><p>'+f.errors.join(', ')+
  '</p><img src="'+f.id+'.png"><img src="'+f.id+'-marked.png"><pre>'+JSON.stringify(f.metrics,null,2)+'</pre></article>');
await writeFile(join(output,'index.html'),'<!doctype html><meta charset=utf-8><title>Depth checks</title><style>body{background:#15171b;color:#eeeff0;font:16px system-ui;margin:3vw}img{width:49%;image-rendering:pixelated}article{border-top:1px solid #444}</style><h1>Workshop depth · '+failed.length+' failures</h1><p>Frame on the left, unexpected pixels marked in pink on the right.</p>'+figures.join(''));
if (failed.length) process.exitCode = 1;

async function replay({base,name}) {
  const module = await import(new URL('viewer/gpu/jp_webgpu.js',base));
  await module.default();
  const canvas=document.querySelector('canvas');
  // Bind the production overlay in an isolated page without starting a second simulation loop.
  for(const id of ['slots','runner-material','hose-power','hose-strength','hose-reading','play-toggle','runner-hud','joint-hud','work-player','work-light','hp','hp-fill','work-speed','work-power','launch','joint-close']){
    const node=document.createElement(id==='runner-material'?'select':'div');node.id=id;document.body.append(node);
  }
  const workshop=await import(new URL('viewer/workshop.js',base));
  const d=name.endsWith('-2x')?2:1;
  const w=288*d,h=212*d,s=0.015;
  canvas.width=w;canvas.height=h;
  let queue;
  const submit=GPUQueue.prototype.submit;
  GPUQueue.prototype.submit=function(...args){queue=this;return submit.apply(this,args);};
  const v=await module.GpuView.create_sandbox(canvas,280,208,s/d,s,115000);
  v.game_world(w,h);
  workshop.install(v,canvas,w,h,0,0,d);
  const overlay=document.querySelector('canvas.workshop');
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  const paint=(m,x,y,r,t)=>v.paint(ids[m],x*d,y*d,r*d,t*d);
  const cube=['cube','large'].includes(name);
  const pile=['sand','wet','dig'].includes(name);
  let peak=0;
  async function tick(n){
    for(let i=0;i<n;i++){
      v.sense();v.step(0,0,false,false,0,0,0,0);
      let timer;
      try{
        await Promise.race([queue.onSubmittedWorkDone(),new Promise((_,reject)=>{
          timer=setTimeout(()=>reject(Error('GPU stalled')),1500);
        })]);
      }finally{clearTimeout(timer);}
      peak=Math.max(peak,v.vmax(),v.body_speed());
      if(!(peak<30 && v.substeps()<v.substep_cap())||v.failed())throw Error('unsafe step '+i);
    }
  }
  const ctx=document.createElement('canvas').getContext('2d',{willReadFrequently:true});
  ctx.canvas.width=w;ctx.canvas.height=h;
  function capture(){
    v.present();workshop.draw();
    ctx.clearRect(0,0,w,h);
    ctx.drawImage(canvas,0,0);
    const body=ctx.getImageData(0,0,w,h).data;
    ctx.drawImage(overlay,0,0);
    return {body,full:ctx.getImageData(0,0,w,h).data};
  }
  paint('rock',4,4,284,30);
  // A sealed pocket of air is a negative control.
  paint('rock',217,30,221,60);paint('rock',241,30,245,60);paint('rock',221,56,241,60);
  const id=cube?v.spawn_gelatin_sized(144,79,ids.honey,name==='large'?2:0):v.spawn_runner(144*d,48*d);
  if(id==null)throw Error('placement');
  v.clear_air(true);v.set_smoothing_rule(0);v.set_lighting(name.endsWith('-lit'));
  await tick(cube?1:15);
  const dry=capture();
  if(!dry.body.some((v,i)=>i%4===3 && v))throw Error('blank reference');
  if(!cube && !dry.body.some((v,i)=>i%4===0 && v>200 && dry.body[i+2]<95))throw Error('missing helmet');
  const off=(x,y)=>4*((h-1-y)*w+x);
  const diff=(a,b,i,j=i)=>Math.max(...[0,1,2,3].map(k=>Math.abs(a[i+k]-b[j+k])));
  const frames=[];
  function check(label,dug=false){
    const {body,full}=capture();
    const image=ctx.canvas.toDataURL();
    const marked=ctx.getImageData(0,0,w,h);
    const metrics={peak:+peak.toFixed(2)},errors=[];
    function test(key,x0,y0,x1,y1,bad,limit=0){
      let count=0;
      for(let y=y0*d;y<y1*d;y++)for(let x=x0*d;x<x1*d;x++){
        const i=off(x,y);
        if(!bad(i,x,y))continue;
        count++;
        marked.data.set([255,0,144,255],i);
      }
      metrics[key]=count;
      if(count>limit)errors.push(key+' '+count+' > '+limit);
    }
    test('cavity',222,31,240,55,i=>body[i+3]!==0);
    if(cube){
      test('dyeAbove',130,87,158,98,i=>diff(dry.body,body,i)>3);
      test('missedCover',129,63,159,75,(i,x,y)=>diff(body,body,i,off(32*d,y))>3);
    }else if(name==='waist'){
      test('streak',132,50,156,51,i=>body[i+3]<245 || body[i+2]>body[i]+12);
    }else if(name==='soles'){
      test('bootGaps',132,31,156,39,i=>body[i+3]<245);
      test('drySlot',62,31,70,39,i=>body[i+3]!==0);
    }else if(pile){
      const [cx,cy]=v.runner_state();
      const x=Math.round(cx), y=Math.round(cy);
      if(dug){
        const visor=a=>a[0]<95 && a[1]>100 && a[2]>120;
        let visible=0, reference=0;
        for(let i=0;i<body.length;i+=4){
          if(visor(body.subarray(i,i+3)))visible++;
          if(visor(dry.body.subarray(i,i+3)))reference++;
        }
        metrics.visor=visible;
        if(!reference || visible<reference*0.9)errors.push('visor still obscured');
        if(v.runner_cover()[40]>0.1 || v.runner_state()[8])errors.push('cover after excavation');
      }else{
        const low=name==='wet'?y+18:y;
        test('bedGaps',10,33,172,77,i=>body[i+3]<245);
        test('pinholes',x-12,low,x+12,y+36,i=>body[i+3]<245);
        test('leaks',x-12,low,x+12,y+36,i=>body[i+3]>244 && !(body[i]===237 && body[i+1]===252 && body[i+2]===255) &&
          (body[i+2]>body[i]+12 || body[i]>body[i+1]+90 || body[i+1]>body[i]+45));
        test('overlay',x-12,low,x+20,y+42,i=>diff(full,body,i)>8);
      }
    }else if(name==='splash'){
      test('suspended',59,43,77,46,i=>body[i+3]!==0);
      test('dimple',96,38,100,40,i=>body[i+3]<250);
    }else if(name==='banks'){
      test('falseBridge',132,42,156,60,i=>diff(full,dry.full,i)>2);
    }else{
      const lava=name.startsWith('lava');
      // With the sun on, reflected light changes brightness above the water.
      // Preserve the dry silhouette and the warm helmet's chroma.
      test('dry',130,53,158,67,i=>{
        if(!name.endsWith('-lit'))return diff(body,dry.body,i)>2;
        const warm=dry.body[i]-dry.body[i+2];
        return body[i+3]!==dry.body[i+3] || (warm>65 && body[i]-body[i+2]<warm*0.75);
      });
      test('holes',130,30,158,53,i=>body[i+3]<250);
      if(lava){
        test('strayArt',126,31,165,53,i=>diff(full,body,i)>2);
        let dashes=0;
        test('exposed',130,30,158,53,(i,x,y)=>{
          if(diff(body,body,i,off(50*d,y))<4)return false;
          const edge=dry.body[i+3]>0 && (y<31*d || [-4*d,4*d,-4*w*d,4*w*d].some(j=>dry.body[i+j+3]===0));
          if(edge && body[i]===38 && body[i+1]===15 && body[i+2]===23){dashes++;return false;}
          return true;
        });
        metrics.dashes=dashes;
        if(dashes<12*d*d || dashes>80*d*d)errors.push('locator length '+dashes);
      }else{
        test('untinted',130,31,158,53,i=>dry.body[i+3]>0 && diff(body,dry.body,i)<5);
      }
    }
    const again=capture();
    test('unstable',4,30,284,138,i=>diff(full,again.full,i)>0);
    ctx.putImageData(marked,0,0);
    frames.push({id:label,image,marked:ctx.canvas.toDataURL(),metrics,errors});
  }
  if(pile){
    if(name==='wet')paint('water',4,30,216,42);
    const bottom=name==='wet'?43:30;
    paint('sand',4,bottom,131,88);paint('sand',157,bottom,216,88);paint('sand',131,69,157,88);
    if(name==='dig'){
      await tick(120);v.erase(20,30,130,120);v.erase(158,30,216,120);v.erase(130,68,158,120);
      await tick(90);check(name,true);
    }else{
      for(const t of [80,160,240]){await tick(80);check(name+'-'+t);}
    }
  }else{
    v.set_hold_matter(true);
    if(name==='waist'){
      paint('sand',100,30,122,87);paint('sand',166,30,188,87);
      paint('sand',122,30,131,49);paint('sand',157,30,166,49);
      paint('sand',122,52,131,87);paint('sand',157,52,166,87);
      paint('sand',131,68,157,87);
      paint('water',122,49,166,52);
    }else if(name==='soles'){
      // The same slit between submerged boots and in a dry, open bank.
      paint('water',104,30,132,42);paint('water',156,30,184,42);
      paint('sand',104,42,132,79);paint('sand',156,42,184,79);
      paint('sand',38,30,60,79);paint('sand',72,30,94,79);
    }else if(name==='splash'){
      paint('water',32,30,122,38);paint('water',32,43,57,47);paint('water',79,43,122,47);
      paint('water',86,38,94,40);paint('water',102,38,113,40);
    }else if(name==='banks'){
      paint('water',90,42,131,60);paint('water',157,42,194,60);
    }else{
      const material=name.startsWith('water')?'water':'lava';
      const top=cube?78:53;
      paint(material,4,30,217,top);paint(material,245,30,284,top);
    }
    await tick(6);check(name);
  }
  return frames;
}
