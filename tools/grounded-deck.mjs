// #484. Workshop scale, cut the deck above a cold pit and a lava pit.
import {chromium} from 'playwright';
import {mkdir,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const [base,out]=process.argv.slice(2);
const cases=['cold','lava'];
await mkdir(out,{recursive:true});
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const failures=[];
try{
 for(const name of cases){
   const tab=await b.newPage(),key=name+'-low';
   tab.on('pageerror',e=>failures.push(e.message));
   tab.on('console',m=>{if(m.type()==='error'||/While validating|device lost/i.test(m.text()))failures.push(m.text().slice(0,160));});
   const url=new URL('?volume-check',base).href;
   await tab.route(url,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
   await tab.goto(url);
   const {shots,...run}=await tab.evaluate(replay,{base,name});
   await tab.close();
   for(const [t,png] of Object.entries(shots))await writeFile(out+'/'+key+'-'+t+'.png',Buffer.from(png.split(',')[1],'base64'));
   await writeFile(out+'/'+key+'.json',JSON.stringify(run)+'\n');
   console.log(key,JSON.stringify(run.summary));
   if(process.env.RECORD!=='1'&&name==='cold'){
     const before=run.series.find(q=>q.t===10);
     const deck=run.series.find(q=>q.t===290);
     const after=run.series.find(q=>q.t===400);
     // At most twice the width in one row. The eraser spans the deck,
     // including the gap at the cut where a few particles can sit.
     assert.equal(before.water,7840);
     assert.equal(deck.water,before.water);
     assert.equal(deck.pose.length,2);
     assert(deck.pose.every(p=>Math.abs(Number(p.split(' ')[3])-4)<0.25));
     assert(deck.rows[10]<=2*192 && deck.crowded<0.05*deck.n);
     assert(after.water>0.98*before.water);
   }
 }
 assert.deepEqual(failures,[]);
}finally{await b.close()}

async function replay({base,name}){
 const d=1;
 const mod=await import(new URL('viewer/gpu/jp_webgpu.js',base));await mod.default();
 const c=document.querySelector('canvas'),w=c.width=288*d,h=c.height=160*d;
 const submit=GPUQueue.prototype.submit;
 let queue;
 GPUQueue.prototype.submit=function(...args){queue=this;return submit.apply(this,args)};
 const v=await mod.GpuView.create_sandbox(c,280,156,.0375/d,.0375,135000);
 v.game_world(w,h);v.clear_air(true);v.set_lighting(false);v.set_smoothing_rule(0);
 const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
 const paint=(m,l,b,r,t)=>{
   if(!ids[m])throw Error('unknown material '+m);
   v.paint(ids[m],l*d,b*d,r*d,t*d);
 };
 const ctx=document.createElement('canvas').getContext('2d',{willReadFrequently:true});
 ctx.canvas.width=w;ctx.canvas.height=h;
 const shots={},series=[];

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
 const hot=name==='lava';
 paint('rock',4,4,48,60);paint('rock',240,4,284,60);
 if(v.platform(48,55,192,5,ids.wood,true)==null)throw Error('no deck');
 if(hot)paint('lava',48,4,240,20);
 paint('water',4,60,284,88);
 for(let t=0;t<=420;t++){
   if(t===20)v.erase(141,54,147,60);
   if(t===300)v.erase(48,4,240,9);
   await step();
   if(t%10)continue;
   let a=v.copy(),cells=new Map(),n=0,low=0,peak=0,maxY=0,water=0;
   for(let j=0;j<a.length;j+=5){
     if(a[j+4]===ids.water)water++;
     let x=Math.floor(a[j]/2),y=Math.floor(a[j+1]/2);
     let k=x+y*144;
     if(y<7)low++;
     n++; maxY=Math.max(maxY,y);
     cells.set(k,(cells.get(k)??0)+1);
     peak=Math.max(peak,cells.get(k));
   }
   const crowded=[...cells.values()].reduce((n,x)=>n+Math.max(0,x-6),0);
   const pose=v.body_trace().split('\n').filter(x=>x.startsWith('body')).slice(0,2);
   const rows=Array(18).fill(0);for(let j=0;j<a.length;j+=5){const y=Math.floor(a[j+1]);if(y>=0&&y<18)rows[y]++;}
   series.push({t,n,rows,water,low,peak,crowded,maxY,pose});
   if([10,60,100,160,240,290,320,400].includes(t)){
     capture();shots[t]=ctx.canvas.toDataURL();
   }
 }
 return {series,shots,summary:series.filter(q=>[10,60,160,290,320,400].includes(q.t)).map(q=>[q.t,q.n,q.water,q.low,q.peak,q.crowded,q.maxY])};
}
