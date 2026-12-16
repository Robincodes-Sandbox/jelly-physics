// FIX-W2. Run against an archived viewer with RECORD=1 to retain failures.
import {chromium} from 'playwright';
import {mkdir,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const [base,out,...only]=process.argv.slice(2);
const cases=['pour','dig','sand','water','ring','gravel','snow','soil','salt','oil','jelly','honey','lava','box'];
await mkdir(out,{recursive:true});
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const failures=[];
try{
 for(const name of only.length?only:cases)for(const d of [1,2]){
   const tab=await b.newPage(),key=name+'-'+(d===1?'low':'high');
   tab.on('pageerror',e=>failures.push(e.message));
   tab.on('console',m=>{if(m.type()==='error'||/While validating|device lost/i.test(m.text()))failures.push(m.text().slice(0,160));});
   const url=new URL('?volume-check',base).href;
   await tab.route(url,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
   await tab.goto(url);
   const {shots,...run}=await tab.evaluate(replay,{base,name,d});
   await tab.close();
   for(const [t,png] of Object.entries(shots))await writeFile(out+'/'+key+'-'+t+'.png',Buffer.from(png.split(',')[1],'base64'));
   await writeFile(out+'/'+key+'.json',JSON.stringify(run)+'\n');
   console.log(key,JSON.stringify(run.summary));
   const q=run.summary;
   if(process.env.RECORD!=='1'&&(q.through||q.exposed||q.floating||q.seam>2||q.crater>12||q.band>12||(name==='pour'&&!q.entry)))failures.push(key);
 }
 assert.deepEqual(failures,[]);
}finally{await b.close()}

async function replay({base,name,d}){
 const mod=await import(new URL('viewer/gpu/jp_webgpu.js',base));await mod.default();
 const c=document.querySelector('canvas'),w=c.width=288*d,h=c.height=160*d;
 const submit=GPUQueue.prototype.submit;
 let queue;
 GPUQueue.prototype.submit=function(...args){queue=this;return submit.apply(this,args)};
 const v=await mod.GpuView.create_sandbox(c,280,156,.015/d,.015,135000);
 v.game_world(w,h);v.clear_air(true);v.set_lighting(false);v.set_smoothing_rule(0);
 const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
 const paint=(m,l,b,r,t)=>{
   if(!ids[m])throw Error('unknown material '+m);
   v.paint(ids[m],l*d,b*d,r*d,t*d);
 };
 const ctx=document.createElement('canvas').getContext('2d',{willReadFrequently:true});
 ctx.canvas.width=w;ctx.canvas.height=h;
 const shots={},series=[],trace=[],times=[];
 const off=(x,y)=>4*((h-1-y)*w+x);
 async function step(){
   v.sense();
   const start=performance.now();
   v.frame(1,0,0,false,false,0,0,0,0);
   let timer;
   try{await Promise.race([queue.onSubmittedWorkDone(),new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('queue timeout')),1800)})]);}
   finally{clearTimeout(timer)}
   const ms=performance.now()-start;
   if(v.failed()||!(v.vmax()<40)||v.substeps()>=v.substep_cap()||ms>1500)throw Error(name+' unsafe frame '+v.ticks());
   return +ms.toFixed(2);
 }
 function capture(){
   v.present();ctx.clearRect(0,0,w,h);ctx.drawImage(c,0,0);
   return ctx.getImageData(0,0,w,h).data;
 }
 const player=name==='sand'||name==='water',pour=name==='pour',dig=name==='dig',box=name==='box';
 const ring=!player&&!pour&&!dig&&!box;
 const m=pour||name==='ring'?'water':dig?'sand':box?'gravel':name;
 const radius=26;
 paint('rock',4,4,284,30);
 if(player&&v.spawn_runner(144*d,48*d)==null)throw Error('no player');
 if(ring&&!v.paint_vessel_world(0,m==='gravel'?ids.brick:ids.rock,144*d,59*d,radius*d,5*d))throw Error('no ring');
 if(box&&!v.body(ids.wood,128*d,30*d,32*d,36*d,new Uint8Array(32*36*d*d).fill(1)))throw Error('no body');
 for(let i=0;i<12;i++)await step();
 const dry=capture();
 const level=player?49:dig?84:pour?68:box?52:59;
 if(!pour)v.set_hold_matter(true);
 if(player||box){
   const gap=player?13:16;
   paint(m,4,30,144-gap,level);paint(m,144+gap,30,284,level);
 }else if(ring){
   // Exclude the actual cavity. The ring contains no water.
   for(let y=30*d;y<level*d;y++){
     const dx=Math.ceil(Math.sqrt(Math.max(0,(radius*d)**2-(y-level*d)**2)));
     v.paint(ids[m],4*d,y,144*d-dx,y+1);
     v.paint(ids[m],144*d+dx+1,y,284*d,y+1);
   }
 }else paint(m,4,30,284,level);
 for(let i=0;i<8;i++)await step();
 const last=pour?120:48;
 for(let t=1;t<=last;t++){
   if(dig&&t===5)v.set_hold_matter(false);
   if(dig&&t===5)v.erase(118*d,46*d,170*d,104*d);
   if(dig&&t===18)v.erase(60*d,42*d,96*d,64*d);
   if(pour&&t===5)paint(m,134,100,154,148);
   if((player||ring||box)&&t===16)paint(m,4,level,player?131:box?128:118,level+6);
   if((player||ring||box)&&t===32){
     v.set_hold_matter(false);
     v.erase(4*d,level*d,(player?131:box?128:118)*d,(level+6)*d);
   }
   if(!dig&&!pour&&t===33)v.set_hold_matter(true);
   const ms=await step();
   if(t>4)times.push(ms);
   trace.push([t,v.copy_tick(),v.copy().length/5,ms]);
   if(t%4!==0)continue;
   const img=capture();
   if([4,8,24,32,40,56,60,84].includes(t)){
     ctx.globalCompositeOperation='destination-over';ctx.fillStyle='#181b30';ctx.fillRect(0,0,w,h);
     ctx.globalCompositeOperation='source-over';shots[t]=ctx.canvas.toDataURL();
   }
   let through=0,exposed=0,floating=0,wet=0,band=0;
   // Count the connected pool separately from the detached sheet above.
   const profile=[],lowerBound=[];
   const topAt=x=>{
     for(let y=h-1;y>=30*d;y--)if(img[off(x,y)+3]>=240)return (y+1)/d;
     return 30;
   };
   const rim=dig?Math.min(topAt(106*d),topAt(182*d)):level;
   const heights=[],expected=[],gaps=[];
   for(let x=42*d;x<246*d;x++){
     let top=0,hole=0,run=0,connected=30*d;
     const cut=dig&&t>=5&&x>=118*d&&x<170*d;
     const ramp=t>=16&&t<32&&!pour&&!dig?6:0;
     const radius=player?13:box?16:26;
     const bank=level+ramp*Math.max(0,Math.min(1,(144+radius-(x+.5)/d)/(2*radius)));
     // The undisturbed 84 px height is no longer a valid reference
     // after the cut slumps. Test every hole under the moving crest,
     // plus an independent maximum recession from the two shoulders.
     const minTop=(pour?level-13:dig?Math.max(topAt(x),cut?rim-12:0):bank-2)*d;
     lowerBound.push(minTop/d);
     for(let y=30*d;y<(pour?96:level+10)*d;y++){
       const i=off(x,y);
       const bg=img[i+3]<240;
       const solid=dry[i+3]>=240;
       const cover=!bg&&(!solid||Math.max(...[0,1,2].map(j=>Math.abs(img[i+j]-dry[i+j])))>=5);
       if(y<Math.floor(minTop)){
         if(bg)through++;
         if(solid&&!cover)exposed++;
       }
       if(cover&&y===connected)connected++;
       if(!cover){run++;continue}
       if(top)hole+=run;
       run=0;top=y+1;
       if(!pour&&y>=(level+ramp+1)*d&&!solid)floating++;
       wet++;
     }
     profile.push(connected/d);
     heights.push(top/d);expected.push(+(dig?rim:bank).toFixed(2));gaps.push(hole);
   }
   const seam=dig||pour?0:+Math.max(...profile.map((y,i)=>Math.abs(y-expected[i]))).toFixed(2);
   const crater=dig?rim-Math.min(...profile.slice(76*d,128*d)):0;
   if(name==='ring'&&t===4){
     for(let y=44*d;y<56*d;y++)for(let i=0;i<3;i++)
       band=Math.max(band,Math.abs(img[off(144*d,y)+i]-img[off(84*d,y)+i]));
   }
   let entry=0;
   if(pour&&t===24){
     // Broken highlights in the impact core, excluding both banks.
     for(let x=132*d;x<156*d;x++)for(let y=57*d;y<70*d;y++)
       if(img[off(x,y)]>=105&&img[off(x,y)+3]>=240)entry++;
   }
   series.push({t,entry,heights,profile,expected,lowerBound,gaps,through,exposed,floating,wet,seam,crater,band});
 }
 times.sort((a,b)=>a-b);
 const summary={median:times[Math.floor(times.length/2)],p95:times[Math.floor(times.length*.95)]};
 for(const k of ['through','exposed','floating','seam','crater','band','entry'])summary[k]=Math.max(...series.map(s=>s[k]));
 return {name,d,level,summary,trace,series,shots};
}
