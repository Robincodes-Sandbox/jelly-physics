// #450. Run the shipped Lava cube page, advancing its WebGPU world one tick at a time.
// node tools/chamber-flow-check.mjs http://127.0.0.1:8796/ target/flow [high low]
import { chromium } from 'playwright';
import { mkdir, writeFile } from 'node:fs/promises';
import { createHash } from 'node:crypto';
const [base,dir,...qualities]=process.argv.slice(2);
await mkdir(dir,{recursive:true});
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
try {
  for(const quality of qualities.length?qualities:['high','low']){
    const d=quality==='high'?2:1;
    const page=await browser.newPage({viewport:{width:3424,height:1208},deviceScaleFactor:0.5,reducedMotion:'reduce'});
    const errors=[];
    page.on('console',m=>{
      if(m.type()==='error'||/device lost|While validating/i.test(m.text()))errors.push(m.text().slice(0,180));
      if(m.text().startsWith('flow '))console.log(quality,m.text());
    });
    page.on('pageerror',e=>errors.push(e.message));
    await page.addInitScript(d=>{
      localStorage.setItem('jp.prefs.simple',JSON.stringify({v:1,brush:'12',density:String(d),hose:{aim:-6,step:23}}));
      // Stop only the viewer's wall clock. Leave loading, setup and graphics intact.
      const raf=window.requestAnimationFrame;
      window.requestAnimationFrame=cb=>cb.name==='frame'?0:raf.call(window,cb);
      const submit=GPUQueue.prototype.submit;
      GPUQueue.prototype.submit=function(...a){window.flowQueue=this;return submit.apply(this,a);};
    },d);
    const response=page.waitForResponse(r=>r.url().includes('/gpu/jp_webgpu_bg.wasm'));
    await page.goto(new URL('?setup=@chamber',base).href,{waitUntil:'domcontentloaded'});
    const wasm=await response;
    const hash=createHash('sha256').update(await wasm.body()).digest('hex');
    await page.waitForFunction(()=>globalThis.jpDebug?.view()?.gelatin_state().length===68);
    const {frames,...run}=await page.evaluate(replay,{d,quality});
    for(const [tick,png] of Object.entries(frames))await writeFile(dir+'/'+quality+'-'+tick+'.png',Buffer.from(png.split(',')[1],'base64'));
    await writeFile(dir+'/'+quality+'.json',JSON.stringify({base,quality,hash,wasm:wasm.url(),...run})+'\n');
    await page.close();
    if(errors.length)throw Error(errors.join('\n'));
  }
}finally{await browser.close();}

async function replay({d,quality}){
  const v=jpDebug.view(),pad=jpDebug.pad();
  const c=document.querySelector('.view canvas'),o=document.querySelector('.view canvas.over');
  const w=o.width/d,h=o.height/d;
  if(v.ticks()!==0 || w!==496 || h!==184 || pad.material!=='water' || pad.brush!=='12' ||
    pad.level!==1 || pad.aim!==-Math.PI/2 || document.querySelector('#res .now').textContent!==quality)throw Error('scene mismatch '+JSON.stringify([v.ticks(),w,h,pad]));
  const src=performance.getEntriesByType('resource').find(r=>r.name.includes('/backdrop.js')).name;
  const sky=await import(src);
  const water=JSON.parse(v.materials()).find(m=>m.name==='water').id;
  const r=Number(pad.brush)*d,pressure=v.hose_range(r)[1];
  const frames={},samples=[],names=['lava','honey','clear'];
  function capture(t){
    sky.refract(v,0,0,o.width,o.height);
    const f=document.createElement('canvas');f.width=w*2;f.height=h*2;
    const g=f.getContext('2d');sky.under(g,f.width,f.height);g.drawImage(c,0,0,f.width,f.height);
    frames[t]=f.toDataURL();
  }
  function centres(){
    const a=v.gelatin_state(),b=[];
    if(a[0] || !a.every(Number.isFinite))throw Error('rupture or invalid chamber');
    for(let i=2;i<a.length;i+=22){
      const x=a[i]/d,y=a[i+1]/d;
      b.push({name:x<160?'honey':x>330?'clear':'lava',x,y});
    }
    return b;
  }
  function sample(t){
    const p=v.copy(),cubes=centres();
    const bins=new Uint16Array(h*61);
    const stats=Object.fromEntries([...names,'far','all'].map(k=>[k,{n:0,sum:0,max:0}]));
    const add=(b,s)=>{b.n++;b.sum+=s;b.max=Math.max(b.max,s);};
    let top=0,spray=0,above=0,section=0,sumX=0,up=0;
    for(let i=0;i<p.length;i+=5){
      if(p[i+4]!==water)continue;
      const x=p[i]/d,y=p[i+1]/d,speed=Math.hypot(p[i+2],p[i+3]);
      if(!Number.isFinite(speed+x+y))throw Error('invalid water at '+t);
      add(stats.all,speed);
      let dist=Infinity,key;
      for(const cube of cubes){
        const q=Math.hypot(x-cube.x,y-cube.y);
        if(q<dist){dist=q;key=cube.name;}
      }
      if(dist<=48)add(stats[key],speed);
      if(dist>=72 && y<h)add(stats.far,speed);
      if(y>=h)above++;
      if(Math.abs(x-w/2)<6 && y<46){section++;sumX+=p[i+2];}
      if(Math.abs(x-w/2)<28 && y>=50 && y<90)up=Math.max(up,p[i+3]);
      const bin=Math.floor((x-4)/8);
      if(bin>=0&&bin<61&&y>=0&&y<h)bins[bin*h+Math.floor(y)]++;
      if(Math.abs(x-w/2)<28 && y<h){top=Math.max(top,y);if(y>90)spray++;}
    }
    const heights=Array.from({length:61},(_,b)=>{
      for(let y=h-1;y>0;y--)if(bins[b*h+y]>=4*d*d && bins[b*h+y-1]>=4*d*d)return y+1;
      return 0;
    });
    const bands={};
    for(const [k,b] of Object.entries(stats))bands[k]={n:b.n,mean:b.n?+(b.sum/b.n).toFixed(4):null,max:b.n?+b.max.toFixed(4):null};
    const avg=(start,n)=>heights.slice(start,start+n).reduce((a,b)=>a+b,0)/n;
    const tilt=+(avg(0,8)-avg(53,8)).toFixed(2);
    const trough=Math.min(...heights.slice(34,46));
    const row={frame:t,tick:v.copy_tick(),heights,tilt,trough,bands,top:+top.toFixed(1),spray,count:p.length/5,cubes,sleep:[...v.settle_counts()].slice(0,3)};
    if(row.tick<t-3 || !row.count || !Number.isFinite(tilt))throw Error('bad sample '+t);
    Object.assign(row,{above,section,vx:section?+(sumX/section).toFixed(4):null,up:+up.toFixed(3)});
    samples.push(row);
    if(t%40===0)console.log('flow',t,stats.all.n,tilt,trough,bands.lava.mean,bands.far.mean,bands.all.max,row.top,row.sleep.join(','));
  }
  console.log('flow',quality,w,h,r,pressure,c.width,c.height);
  for(let t=1;t<=900;t++){
    // Reload at 19:36:01. Leftward jet over the surface, erase the middle,
    // left and right chambers, then repeat the leftward sweep in open water.
    const first=t>90&&t<=136,second=t>590&&t<=622,last=t>870&&t<=878;
    if([390,410,470].includes(t)){
      const b=centres().find(b=>b.name===(t===390?'lava':t===410?'honey':'clear'));
      if(!b)throw Error('missing chamber at '+t);
      v.erase(...[b.x-6,b.y-6,b.x+6,b.y+6].map(x=>Math.round(x*d)));
    }
    const u=first?(t-90)/46:(t-590)/32;
    const x=first?0.716-0.016*u:last?0.73:0.69+0.02*u,y=first?0.705+0.039*Math.sin(Math.PI*u):0.59;
    v.sense();
    v.frame(1,c.width*x,c.height*y,first||second||last,false,r,water,pad.aim,pressure);
    if([90,120,150,180,220,260,300,380,450,540,610,670,740,840,880].includes(t))capture(t);
    const start=performance.now();
    await flowQueue.onSubmittedWorkDone();
    if(v.failed()||v.ticks()!==t||v.substeps()>=v.substep_cap()||!(Math.max(v.vmax(),v.body_speed())<45)||performance.now()-start>1800)throw Error('unsafe tick '+t+' '+v.vmax());
    if(t%10===0)sample(t);
  }
  return {w,h,d,r,pressure,frames,samples};
}
