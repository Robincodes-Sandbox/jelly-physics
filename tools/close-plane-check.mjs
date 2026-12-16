// node tools/close-plane-check.mjs http://127.0.0.1:8796/ target/front [low high low-open high-open]
// RECORD=1 captures the same data without judging the old viewer.
// FIX-W1. Inspect the same field draw.wgsl composites, plus the actual particle readback.
import {chromium} from 'playwright';
import {mkdir,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const [base,out,...modes]=process.argv.slice(2);
await mkdir(out,{recursive:true});
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
try{
 for(const mode of modes.length?modes:['low','low-open','high','high-open']){
  const page=await b.newPage(),errors=[];
  page.on('console',m=>{if(m.type()==='error'||m.text().includes('While validating'))errors.push(m.text().slice(0,200));});
  page.on('pageerror',e=>errors.push(e.message));
  const url=new URL('?close-check&backdrop=city',base).href;
  await page.route(url,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
  await page.goto(url);
  const {images,...run}=await page.evaluate(test,{base,legacy:process.env.RECORD==='1',d:mode.startsWith('high')?2:1,cube:!mode.endsWith('open')}).catch(e=>{console.error(errors);throw e});
  await page.close();
  assert.deepEqual(errors,[]);
  for(const [t,img] of Object.entries(images))await writeFile(out+'/'+mode+'-'+t+'.png',Buffer.from(img.split(',')[1],'base64'));
  await writeFile(out+'/'+mode+'.json',JSON.stringify(run)+'\n');
  console.log(mode,JSON.stringify(run.summary));
  if(process.env.RECORD!=='1'){
    const q=run.summary;
    assert.equal(q.initial,8960*run.d**2);
    assert.equal(q.delta,0,'unaccounted particle change');
    assert.ok(q.right<=120&&q.left<=210,'quarter-bank exchange');
    if(run.cube){
      assert.ok(q.seam.p99<=2&&q.seam.peak<=4,'one continuous wave at both edges');
      assert.equal(q.seam.missing,0,'holes under the front contour');
      assert.ok(q.joined>=8,'the falling sheet must reach the pool');
      assert.deepEqual(q.air,{hole:0,sky:0,n:10880*run.d**2});
    }
  }
 }
}finally{await b.close()}

async function test({base,d,cube,legacy}){
 const gpu=await import(new URL('viewer/gpu/jp_webgpu.js',base));await gpu.default();
 const sky=await import(new URL('viewer/backdrop.js',base));
 const c=document.querySelector('canvas'),w=c.width=288*d,h=c.height=160*d;
 const make=GPUDevice.prototype.createBuffer;
 let device,density;
 GPUDevice.prototype.createBuffer=function(o){
   const buffer=make.call(this,o);
   if(o.label==='view density'){device=this;density=buffer}
   return buffer;
 };
 const v=await gpu.GpuView.create_sandbox(c,280,156,.0375/d,.0375,115000);
 v.game_world(w,h);sky.attach(c,v,w,h,.0375/d);
 const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
 const water=(x,y,r,t)=>v.paint(ids.water,x*d,y*d,r*d,t*d);
 if(!density)throw Error('no view density');
 const size=w*h*8,read=device.createBuffer({size,usage:GPUBufferUsage.MAP_READ|GPUBufferUsage.COPY_DST});
 const images={},trace=[],surface=[],times=[];
 const frame=document.createElement('canvas');frame.width=576;frame.height=320;
 const ctx=frame.getContext('2d');
 water(4,4,284,36);
 if(cube&&v.spawn_gelatin(144*d,94*d,ids.lava)==null)throw Error('placement');
 const end=cube?780:600;
 for(let t=1;t<=end;t++){
   if(t===241)v.erase(174*d,4*d,284*d,60*d);
   if(t===601)water(138,74,150,142);
   if(t===711)water(22,65,120,95);
   v.sense();
   const start=performance.now();
   v.frame(1,0,0,false,false,0,0,0,0);
   if([240,264,300,360,625,639,648,660,745,775].includes(t)){
     sky.refract(v,0,0,w,h);sky.under(ctx,frame.width,frame.height);ctx.drawImage(c,0,0,frame.width,frame.height);
     images[t]=frame.toDataURL();
   }
   await device.queue.onSubmittedWorkDone();
   const ms=performance.now()-start;
   if(v.failed()||!(v.vmax()<32)||v.substeps()>=v.substep_cap()||ms>1800)throw Error('guard '+[t,ms,v.vmax()]);
   if(t>30&&!images[t])times.push(ms);
   const a=v.gelatin_state(),p=v.copy();
   if(a[0]||!a.every(Number.isFinite)||a.length!==(cube?24:2)||!p.every(Number.isFinite))throw Error('invalid state '+t);
   let left=0,right=0;
   for(let i=0;i<p.length;i+=5){
     if(p[i+4]!==ids.water)throw Error('unexpected material');
     left+=p[i]<114*d;right+=p[i]>=174*d;
   }
   trace.push([t,v.copy_tick(),p.length/5,left,right,v.depth_outflow(ids.water),+ms.toFixed(2)]);
   if(!cube||t<180||t%4)continue;
   const cmd=device.createCommandEncoder();
   cmd.copyBufferToBuffer(density,0,read,0,size);device.queue.submit([cmd.finish()]);
   await read.mapAsync(GPUMapMode.READ);
   const z=new Uint32Array(read.getMappedRange());
   const cx=Math.round(a[2]/d),yc=a[3]/d;
   const wet=(x,y)=>{const i=y*w+x,e=z[w*h+i];return !!((e&65536)||((e&131072)&&(z[i]>>>24)>8));};
   const heights=[],gaps=[];
   for(let x=(cx-45)*d;x<(cx+45)*d;x++){
     let top=0,dry=0,holes=0;
     for(let y=5*d;y<Math.min(h,Math.floor((yc+22)*d));y++){
       if(!wet(x,y)){dry++;continue}
       if(top&&dry)holes+=dry;
       top=y+1;dry=0;
     }
     heights.push(top/d);gaps.push(holes);
   }
   read.unmap();
   surface.push({t,cx,yc:+yc.toFixed(2),heights,gaps});
 }
 times.sort((a,b)=>a-b);
 const pick=t=>trace.find(row=>row[1]===t);
 const initial=pick(240),after=pick(241);
 // Arrival of 25% of the removed bank on the depleted right and equivalent loss from the left.
 const amount=(initial[4]-after[4])/4;
 const crossing=(i,sign)=>trace.find(r=>r[1]>241&&r[1]<=600&&sign*(r[i]-after[i])>=amount)?.[1]-241;
 const window=surface.filter(s=>s.t>=276&&s.t<=400);
 const steps=[],voids=[];
 for(const {heights:h,gaps:g} of window){
   for(let i=18*d;i<72*d;i++)steps.push(Math.abs(h[i+1]-h[i]));
   voids.push(...g.slice(22*d,68*d));
 }
 steps.sort((a,b)=>a-b);
 const seam=cube?{peak:steps.at(-1),p99:steps[Math.floor(steps.length*.99)],missing:voids.reduce((a,b)=>a+b,0)}:null;
 const contact=surface.filter(s=>s.t>=620&&s.t<=664).map(s=>{
   let width=0;
   for(let i=31*d;i<59*d;i++)if(!s.gaps[i]&&s.heights[i]>s.yc+19)width++;
   return [s.t,width/d];
 });
 // Hold the same air pocket and open slot apart. Sample the actual canvas
 // alpha before the skyline is drawn. Opaque scenery would hide a miss.
 const air={hole:0,sky:0};
 if(cube){
   v.reset();v.set_hold_matter(true);
   // Advance the old viewer past its stale body stamps before painting.
   if(legacy){v.frame(1,0,0,false,false,0,0,0,0);await device.queue.onSubmittedWorkDone();}
   water(40,4,240,28);water(40,28,76,68);water(124,28,166,68);
   water(190,28,240,68);water(76,48,124,68);
   for(let i=0;i<6;i++){
     v.sense();v.frame(1,0,0,false,false,0,0,0,0);
     await device.queue.onSubmittedWorkDone();
   }
   air.n=v.copy().length/5;
   if(v.gelatin_state().length!==2)throw Error('fixture reset');
   v.present();ctx.clearRect(0,0,576,320);ctx.drawImage(c,0,0,w,h);
   const data=ctx.getImageData(0,0,w,h).data;
   for(let y=32*d;y<44*d;y++)for(let x=80*d;x<120*d;x++){
     const a=4*((h-1-y)*w+x)+3;
     if(data[a]<192)air.hole++;
     if(x>=104*d&&data[a+4*66*d]>0)air.sky++;
   }
   sky.under(ctx,576,320);ctx.drawImage(c,0,0,576,320);images.pocket=frame.toDataURL();
 }
 const balance=trace.filter(r=>r[1]>0).map(([,tick,n,,,out])=>{
   const pours=(tick>=601?816:0)+(tick>=711?2940:0);
   return n+out-((tick<=240?initial:after)[2]+pours*d*d);
 });
 const summary={seam,air,delta:Math.max(...balance.map(Math.abs)),joined:Math.max(0,...contact.map(r=>r[1])),left:crossing(3,-1),right:crossing(4,1),initial:initial[2],after:after[2],final:trace.at(-1)[2],
   median:+times[Math.floor(times.length/2)].toFixed(2),p95:+times[Math.floor(times.length*.95)].toFixed(2)};
 return {d,cube,summary,trace,surface,contact,images};
}
