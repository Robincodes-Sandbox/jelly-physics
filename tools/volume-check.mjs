// FIX-W2. Run against an archived viewer with RECORD=1 to retain failures.
import {chromium} from 'playwright';
import {mkdir,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const [base,out,...only]=process.argv.slice(2);
const cases=['pour','dig','undercut','sand','water','wade','ring','gravel','snow','soil','salt','oil','jelly','honey','lava','box'];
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
   const flatLid=name==='pour'&&(!q.entry||q.dip<3||q.dip>11||q.plateau>12||q.foam<2);
   const dryWalk=name==='wade'&&(q.travel<20||q.immersion<0.15);
   // A moving wave can rise 6 px on the leading flank. Held crests
   // are compared to the interpolated bank within 2 px.
   if(process.env.RECORD!=='1'&&(q.streaks||q.spikes||q.falseFill||q.through||q.exposed||q.floating||
      q.seam>(name==='wade'?6:2)||q.crater>12||q.band>12||flatLid||dryWalk))failures.push(key);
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
 if(name==='arc'||name==='pockets'){
   // Held geometry separates extra optical coverage from motion of particles.
   v.set_hold_matter(true);
   paint('rock',4,4,284,30);
   if(name==='arc'){
     paint('water',4,30,284,56);
     for(let x=72;x<192;x++){
       const y=80+Math.round(17*(1-((x-132)/60)**2));
       paint('water',x,y,x+1,y+(x%11<6?5:2));
     }
   }else{
     paint('sand',4,30,284,50);
     paint('sand',4,54,284,90);
     for(const [l,r] of [[4,84],[94,120],[130,284]])paint('sand',l,50,r,54);
     for(const x of [84,120])paint('water',x,50,x+10,54);
     paint('water',4,90,284,132);
   }
   await step();
   const img=capture();
   shots[0]=ctx.canvas.toDataURL();
   const bad=(x,y)=>{
     const j=off(x,y);
     if(name==='arc')return img[j+3]>0;
     return img[j]<img[j+2]+32;
   };
   let streaks=0;
   const [l,b,r,t]=name==='arc'?[90,61,174,84]:[97,50,117,54];
   for(let y=b*d;y<t*d;y++)for(let x=l*d;x<r*d;x++)streaks+=Number(bad(x,y));
   // Every interior column beneath the stream has the same water depth.
   let band=0;
   if(name==='arc')for(let y=33*d;y<53*d;y++)for(let x=40*d;x<246*d;x++){
     for(let k=0;k<3;k++)band=Math.max(band,Math.abs(img[off(x,y)+k]-img[off(45*d,y)+k]));
   }
   return {shots,summary:{streaks,band}};
 }
 const player=name==='sand'||name==='water',pour=name==='pour',undercut=name==='undercut',dig=name==='dig'||undercut,box=name==='box';
 const wade=name==='wade';
 const ring=!wade&&!player&&!pour&&!dig&&!box;
 const m=wade||pour||name==='ring'?'water':dig?'sand':box?'gravel':name;
 const radius=26;
 paint('rock',4,4,284,30);
 if(wade&&v.spawn_runner(92*d,48*d)==null)throw Error('no wader');
 if(player&&v.spawn_runner(144*d,48*d)==null)throw Error('no player');
 if(ring&&!v.paint_vessel_world(0,m==='gravel'?ids.brick:ids.rock,144*d,59*d,radius*d,5*d))throw Error('no ring');
 if(box&&!v.body(ids.wood,128*d,30*d,32*d,36*d,new Uint8Array(32*36*d*d).fill(1)))throw Error('no body');
 for(let i=0;i<12;i++)await step();
 const dry=capture();
 const level=wade?46:player?49:dig?84:pour?68:box?52:59;
 if(!pour&&!wade)v.set_hold_matter(true);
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
   if(undercut&&t===23)v.erase(60*d,30*d,96*d,64*d);
   if(pour&&t===5)paint(m,134,100,154,148);
   if((player||ring||box)&&t===16)paint(m,4,level,player?131:box?128:118,level+6);
   if((player||ring||box)&&t===32){
     v.set_hold_matter(false);
     v.erase(4*d,level*d,(player?131:box?128:118)*d,(level+6)*d);
   }
   if(wade)v.runner_input(1,false,false,252*d,48*d,false,1);
   if(!wade&&!dig&&!pour&&t===33)v.set_hold_matter(true);
   const ms=await step();
   if(t>4)times.push(ms);
   trace.push([t,v.copy_tick(),v.copy().length/5,ms]);
   if(!undercut&&t%4!==0)continue;
   const img=capture();
   if([4,8,24,28,32,40,56,60,84].includes(t)||(undercut&&[18,22,23].includes(t))){
     ctx.globalCompositeOperation='destination-over';ctx.fillStyle='#181b30';ctx.fillRect(0,0,w,h);
     ctx.globalCompositeOperation='source-over';shots[t]=ctx.canvas.toDataURL();
   }
   const runner=wade?v.runner_state():null;
   const cx=wade?runner[0]/d:0;
   let through=0,exposed=0,floating=0,wet=0,band=0;
   // Count the connected pool separately from the detached sheet above.
   const profile=[],lowerBound=[];
   const topAt=x=>{
     for(let y=h-1;y>=30*d;y--)if(img[off(x,y)+3]>=240)return (y+1)/d;
     return 30;
   };
   const bankAt=side=>{
     const levels=[];
     for(let k=18;k<25;k++)levels.push(topAt(Math.round((cx+side*k)*d)));
     return levels.sort((a,b)=>a-b)[3];
   };
   const left=wade?bankAt(-1):0,right=wade?bankAt(1):0;
   const rim=dig?Math.min(topAt(106*d),topAt(182*d)):level;
   const heights=[],expected=[],gaps=[],openings=[];
   for(let x=42*d;x<246*d;x++){
     let top=0,hole=0,run=0,connected=30*d;
     const cut=dig&&t>=5&&x>=118*d&&x<170*d;
     const ramp=t>=16&&t<32&&!pour&&!dig?6:0;
     const radius=player?13:box?16:26;
     const bank=wade?left+(right-left)*Math.max(0,Math.min(1,(x/d-cx+16)/32)):level+ramp*Math.max(0,Math.min(1,(144+radius-(x+.5)/d)/(2*radius)));
     // The undisturbed 84 px height is no longer a valid reference
     // after the cut slumps. Test every hole under the moving crest,
     // plus an independent maximum recession from the two shoulders.
     const minTop=(wade?Math.min(left,right,level)-7:pour?level-13:dig?Math.max(topAt(x),cut?rim-12:0):bank-2)*d;
     lowerBound.push(minTop/d);
     for(let y=30*d;y<(pour?96:level+10)*d;y++){
       const i=off(x,y);
       const bg=img[i+3]<240;
       const solid=!wade&&dry[i+3]>=240;
       const cover=!bg&&(!solid||Math.max(...[0,1,2].map(j=>Math.abs(img[i+j]-dry[i+j])))>=5);
       if(y<Math.floor(minTop)){
         if(bg){
           through++;
           if(openings.length<32)openings.push([x/d,y/d,img[i+3]]);
         }
         if(solid&&!cover)exposed++;
       }
       if(cover&&y===connected)connected++;
       if(!cover){run++;continue}
       if(top)hole+=run;
       run=0;top=y+1;
       if(!wade&&!pour&&y>=(level+ramp+1)*d&&!solid)floating++;
       wet++;
     }
     profile.push(connected/d);
     heights.push(top/d);expected.push(+(dig?rim:bank).toFixed(2));gaps.push(hole);
   }
   let seam=dig||pour||wade?0:+Math.max(...profile.map((y,i)=>Math.abs(y-expected[i]))).toFixed(2);
   if(wade){
     // The helmet extends above the pool. Measure the waterline on
     // either exposed flank and the core for air under the moving feet.
     for(let i=0;i<profile.length;i++){
       const dx=Math.abs(42+i/d-cx);
       if(dx>=15&&dx<=18)seam=Math.max(seam,Math.abs(profile[i]-expected[i]));
     }
     seam=+seam.toFixed(2);
   }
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
   let dip=0,plateau=0,foam=0;
   if(pour&&t===60){
     const at=x=>profile[(x-42)*d];
     const shoulder=(at(117)+at(171))/2;
     dip=+(shoulder-(at(142)+at(144)+at(146))/3).toFixed(2);
     let flat=0,previous=-1;
     for(let x=118*d;x<170*d;x++){
       const y=profile[x-42*d]*d;
       flat=previous===y?flat+1:1;
       plateau=Math.max(plateau,flat/d);previous=y;
       for(let j=1;j<=2*d;j++)if(img[off(x,y-j)]>126)foam++;
     }
   }
   series.push({t,entry,dip,plateau,foam,cx,left,right,immersion:wade?runner[10]:0,heights,profile,expected,lowerBound,gaps,openings,through,exposed,floating,wet,seam,crater,band});
 }
 times.sort((a,b)=>a-b);
 const summary={median:times[Math.floor(times.length/2)],p95:times[Math.floor(times.length*.95)]};
 for(const k of ['through','exposed','floating','seam','crater','band','entry'])summary[k]=Math.max(...series.map(s=>s[k]));
 if(undercut){
   summary.spikes=0;
   for(const s of series){
     const p=s.profile;
     s.spikes=0;
     for(let i=1;i+1<p.length;i++){
       const a=p[i]-p[i-1],b=p[i]-p[i+1];
       if(a*b>0&&Math.min(Math.abs(a),Math.abs(b))>3)s.spikes++;
     }
     summary.spikes+=s.spikes;
   }
   // Removing the entire roof makes the centre a real open shaft.
   v.erase(60*d,30*d,96*d,104*d);
   await step();
   const img=capture();
   summary.falseFill=0;
   for(let x=66*d;x<90*d;x++)for(let y=31*d;y<70*d;y++)
     if(img[off(x,y)+3]>=240)summary.falseFill++;
   ctx.globalCompositeOperation='destination-over';ctx.fillStyle='#181b30';ctx.fillRect(0,0,w,h);
   shots[49]=ctx.canvas.toDataURL();
 }
 if(pour)for(const k of ['dip','plateau','foam'])summary[k]=series.find(s=>s.t===60)[k];
 if(wade){
   summary.travel=+(series.at(-1).cx-series[0].cx).toFixed(2);
   summary.immersion=+Math.max(...series.map(f=>f.immersion)).toFixed(3);
 }
 return {name,d,level,summary,trace,series,shots};
}
