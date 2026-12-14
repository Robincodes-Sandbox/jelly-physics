// ADR 0140. Equal inflow into a closed tank. Count both the slice and the depth exit.
import { createRequire } from 'node:module';
import { mkdir, writeFile } from 'node:fs/promises';
import { join } from 'node:path';
const { chromium }=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base=new URL(process.argv[2]??'https://pixel-game-4.projects.localhost/b/feat-rendering/').href;
const out=process.argv[3]??'target/depth-visual';
await mkdir(out,{recursive:true});
const cases=process.argv.length>4?process.argv.slice(4):['water','jet','honey','sand','paint','water-2x'];
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const results=[],failures=[];
try{
  for(const name of cases){
    const [normal,spread]=await pair(name);
    const check=(ok,why)=>{if(!ok)failures.push(name+' '+why);};
    check(normal.gone===0 && normal.final===normal.total,'flat control lost matter');
    check(normal.early===spread.early && normal.early>0,'nozzle flow changed');
    check(Math.abs(normal.flight-spread.flight)<0.01 && (name==='paint'||normal.flight<0),'fall changed');
    check(normal.final===spread.total,'unaccounted mass');
    if(name.startsWith('water') || name==='jet')check(spread.mid>normal.final*0.08,'no appreciable spreading during pour');
    if(name!=='paint')check(spread.mid>0,'no spreading during pour');
    check(spread.gone===spread.late,'old pool continued to drain');
    if(name==='paint')check(spread.gone===0,'paint drained');
    else{
      const max=name==='sand'?0.25:name==='honey'?1/3:0.5;
      const fraction=spread.gone/normal.final;
      check(fraction>=max*0.66 && fraction<=max+0.002,'outflow fraction '+fraction);
      if(name.startsWith('water')||name==='jet')check(spread.height<0.76*normal.height,'pool too high');
    }
  }
}finally{await browser.close();}
await writeFile(join(out,'pours.json'),JSON.stringify({results,failures},null,2)+'\n');
const pairs=cases.map(name=>{
  const rows=results.filter(r=>r.name===name);
  const panels=rows.map(row=>{
    const id='pour-'+name+(row.depth?'-depth-':'-flat-');
    const label=row.depth?'Depth enabled':'Flat control';
    return '<figure><h3>'+label+'</h3><img src="'+id+'flow.png"><img src="'+id+'pool.png">'+
      '<figcaption>'+row.final+' in the slice · '+row.gone+' in depth · '+row.height+' px high</figcaption></figure>';
  });
  return '<section><h2>'+name+'</h2><div>'+panels.join('')+'</div></section>';
});
await writeFile(join(out,'pours.html'),'<!doctype html><meta charset=utf-8><title>Equal pours</title>'+
  '<style>body{background:#15171b;color:#eeeff0;font:16px system-ui;margin:3vw;max-width:900px}'+
  'div{display:grid;grid-template-columns:1fr 1fr;gap:14px}figure{margin:0}img{width:100%;image-rendering:pixelated}</style>'+
  '<h1>Equal pours · '+failures.length+' failures</h1><p>At shutoff above, after settling below. Height uses the 95th percentile.</p>'+
  pairs.join(''));
if(failures.length)throw Error(failures.join('\n'));

async function pair(name){
  const pair=[];
  for(const depth of [false,true]){
    const page=await browser.newPage({ignoreHTTPSErrors:true});
    page.on('pageerror',e=>failures.push(e.message));
    page.on('console',m=>{if(m.type()==='error'||/rust panic|device lost|\[Invalid /i.test(m.text()))failures.push(m.text());});
    const url=new URL('?pour-probe',base).href;
    await page.route(url,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
    await page.goto(url);
    const {shots,...row}=await page.evaluate(tank,{base,name,depth});
    console.log(name,depth?'depth':'flat',JSON.stringify(row));
    pair.push(row);results.push({name,depth,...row});
    for(const [t,png] of Object.entries(shots)){
      await writeFile(join(out,'pour-'+name+(depth?'-depth-':'-flat-')+t+'.png'),Buffer.from(png.split(',')[1],'base64'));
    }
    await page.close();
  }
  return pair;
}

async function tank({base,name,depth}){
  const module=await import(new URL('viewer/gpu/jp_webgpu.js',base));
  await module.default();
  const c=document.querySelector('canvas'),d=name.endsWith('-2x')?2:1;
  const w=c.width=160*d,h=c.height=140*d;
  const frame=document.createElement('canvas');
  frame.width=w;frame.height=h;
  let queue;
  const submit=GPUQueue.prototype.submit;
  GPUQueue.prototype.submit=function(...args){queue=this;return submit.apply(this,args);};
  const v=await module.GpuView.create_sandbox(c,152,136,0.015/d,0.015,30000*d*d);
  v.game_world(w,h);
  if(!depth)v.set_pour_depth(false);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  const material=['jet','paint','water-2x'].includes(name)?ids.water:ids[name];
  if(!material)throw Error('Unknown material '+name);
  v.paint(ids.rock,4*d,4*d,156*d,16*d);
  if(name==='paint')v.paint(material,4*d,16*d,156*d,32*d);
  let early,peak=0,gone,mid,flight;
  const shots={};
  const duration=108;
  for(let t=0;t<duration+320;t++){
    v.sense();
    v.step(80*d,26*d,t<duration && name!=='paint',false,24*d,material,0,name==='jet'?2050:0);
    if(t===duration-1 || t===duration+319){
      v.present();
      frame.getContext('2d').drawImage(c,0,0);
      shots[t===duration-1?'flow':'pool']=frame.toDataURL();
    }
    let timer;
    try{
      await Promise.race([queue.onSubmittedWorkDone(),new Promise((_,reject)=>{
        timer=setTimeout(()=>reject(Error('GPU stalled')),1500);
      })]);
    }finally{clearTimeout(timer);}
    peak=Math.max(peak,v.vmax());
    if(!(peak<30 && v.substeps()<v.substep_cap())||v.failed())throw Error('unsafe tick '+t);
    if(t===12){
      early=v.particles();
      const snapshot=v.copy();
      let speed=0;
      for(let i=0;i<snapshot.length;i+=5)speed+=snapshot[i+3];
      flight=+(speed/(snapshot.length/5)).toFixed(4);
      if(v.depth_outflow(material))throw Error('lost mass in flight');
    }
    if(t===duration)mid=v.depth_outflow(material);
    if(t===duration+250)gone=v.depth_outflow(material);
  }
  const copy=v.copy(),heights=[];
  for(let i=0;i<copy.length;i+=5){
    if(copy[i+4]!==material || !Number.isFinite(copy[i]+copy[i+1]+copy[i+2]+copy[i+3]))throw Error('unexpected parcel');
    heights.push(copy[i+1]/d-16);
  }
  heights.sort((a,b)=>a-b);
  const height=heights[Math.floor(0.95*heights.length)];
  const final=heights.length,late=v.depth_outflow(material);
  if(final!==v.particles())throw Error('stale readback');
  v.reset();
  if(v.depth_outflow(material)!==0)throw Error('stale counter');
  return {early,flight,mid,final,gone,late,total:final+late,height:+height.toFixed(2),peak:+peak.toFixed(2),shots};
}
