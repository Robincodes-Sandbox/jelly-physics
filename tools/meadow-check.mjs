import {chromium} from 'playwright';
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const p=await b.newPage({viewport:{width:1280,height:720}});
p.on('pageerror',e=>console.error(e.message));
p.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,300))});
import assert from 'node:assert/strict';
import {mkdir,writeFile} from 'node:fs/promises';
import {join} from 'node:path';

function timings(trip){
  // At 120 Hz some animation callbacks have no new physics picture.
  const intervals=[];
  let elapsed=0;
  for(let i=1;i<trip.length;i++){
    elapsed+=trip[i][1];
    if(trip[i][0]!==trip[i-1][0]){
      intervals.push(elapsed);
      elapsed=0;
    }
  }
  intervals.sort((a,b)=>a-b);
  const percentile=p=>+intervals[Math.floor(p*intervals.length)].toFixed(2);
  return {pictures:intervals.length,updateP50:percentile(.5),updateP95:percentile(.95)};
}

const url=new URL(process.argv[2]||'http://127.0.0.1:8796/b/feat-game-engine/game/');
url.searchParams.set('classic','1');
url.searchParams.set('record','1');
const out=process.argv[3]||'target/high-meadow';
const errors=[];
p.on('pageerror',e=>errors.push(e.message));
p.on('console',m=>{
  if(m.type()==='error'||/While validating|\[Invalid /.test(m.text()))errors.push(m.text());
});
const wait=(condition)=>p.waitForFunction(condition,null,{timeout:18000});
const shot=name=>p.screenshot({path:join(out,name+'.png')});
const survey=()=>p.evaluate(()=>measure.survey());
const read=()=>p.evaluate(()=>measure.read());
const frames=()=>p.evaluate(()=>window.framesTaken.splice(0));
const start=async()=>{
  await p.goto(url.href);
  await wait(()=>window.measure?.read().tick>=20);
  await p.evaluate(()=>{
    window.framesTaken=[];
    let prev;
    function sample(now){
      const {tick,particles,player,left,span}=measure.read();
      if(prev)framesTaken.push([tick,+(now-prev).toFixed(2),+player[0].toFixed(2),+left.toFixed(2),particles,span]);
      prev=now;
      requestAnimationFrame(sample);
    }
    requestAnimationFrame(sample);
  });
};
try{
  await mkdir(out,{recursive:true});
  await start();
  const spawn=await read(),initial=await survey();
  assert.equal(spawn.particles,0);
  assert.equal(initial.intact,initial.total);
  await shot('start');
  await frames();
  await p.keyboard.down('d');
  await wait(()=>measure.read().player[0]>740);
  await p.keyboard.up('d');
  const trip=await frames();
  await p.waitForTimeout(1850);
  const right=await read();
  assert(right.left>508);
  assert(trip.every(([,ms,x,left,n,span])=>n===0&&x-left>6&&x-left<span-6));
  assert(Math.max(...trip.slice(1).map((r,i)=>Math.abs(r[3]-trip[i][3])))<12);
  await p.keyboard.down('a');
  await wait(()=>measure.read().player[0]<390);
  await p.keyboard.up('a');
  await p.waitForTimeout(1850);
  await shot('centre');
  const centre=await read();
  assert(Math.abs(centre.player[0]-centre.left-128)<5);
  await p.setViewportSize({width:390,height:844});
  await p.waitForTimeout(650);
  const phone=await read();
  const target=await p.evaluate(()=>{
    const r=document.querySelector('#stage').getBoundingClientRect();
    return measure.aim([r.x+r.width/2,r.y+r.height/2]);
  });
  assert(Math.abs(target[0]-phone.player[0])<2&&Math.abs(target[1]-72)<1);
  assert(Math.abs(phone.player[0]-centre.player[0])<1);
  await shot('phone');
  await p.setViewportSize({width:1280,height:720});
  await p.keyboard.down('a');
  await wait(()=>measure.read().player[0]<62);
  await p.keyboard.up('a');
  await p.waitForTimeout(1850);
  const back=await read(),reverse=await frames();
  assert(back.left<1);
  assert.equal((await survey()).intact,initial.total);

  await start();
  const box=await p.locator('#stage').boundingBox();
  await p.keyboard.press('3');
  await p.mouse.click(box.x+box.width*110/256,box.y+box.height*139/144);
  await wait(()=>measure.read().particles>0);
  await shot('impact');
  await p.waitForTimeout(1250);
  await shot('after');
  const after=await survey(),end=await read(),cut=await frames();
  const xs=after.changed.map(([x])=>x),ys=after.changed.map(([,y])=>y);
  const bounds=[Math.min(...xs),Math.min(...ys),Math.max(...xs),Math.max(...ys)];
  const dt=trip.map(f=>f[1]).sort((a,b)=>a-b);
  const stats={spawn:spawn.particles,cells:initial.total,walkFrames:dt.length,...timings(trip),
    p50:dt[Math.floor(dt.length*.5)],p95:dt[Math.floor(dt.length*.95)],
    player:[spawn,centre,right,back].map(r=>+r.player[0].toFixed(2)),
    camera:[spawn,centre,right,back].map(r=>+r.left.toFixed(2)),
    phoneSpan:+phone.span.toFixed(2),phoneAimX:+target[0].toFixed(2),
    cut:xs.length,bounds,intact:after.intact,particles:end.particles};
  console.log(stats);
  await writeFile(join(out,'run.json'),JSON.stringify({stats,columns:['tick','intervalMs','playerX','left','particles','span'],trip,reverse,cut,changed:after.changed}));
  assert(xs.length>0&&bounds[2]-bounds[0]<64&&bounds[3]-bounds[1]<64);
  assert(end.particles===xs.length&&after.intact+xs.length===initial.total);
  assert.deepEqual(errors,[]);
}finally{await b.close()}
