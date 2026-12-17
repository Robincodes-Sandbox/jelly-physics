import {chromium} from 'playwright';
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const p=await b.newPage({viewport:{width:1280,height:720}});
p.on('pageerror',e=>console.error(e.message));
p.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,300))});
import fs from 'node:fs';
import assert from 'node:assert/strict';
try{
  await p.goto(new URL('world.js',process.argv[2]||'http://127.0.0.1:8796/b/feat-game-engine/game/').href);
  const data=await p.evaluate(async()=>{
    const {connect}=await import('./engine.js'),{generate,seed,width,height}=await import('./world.js');
    const {anchor}=await import('./terrain.js');
    const canvas=()=>Object.assign(document.createElement('canvas'),{width,height});
    const w=generate(seed),e=await connect(canvas(),canvas(),seed);
    anchor(w,e);
    const runs=[];
    for(const shelf of w.beds.filter(b=>b.base>4))for(const axis of [1,-1])for(const hold of [40,6,15])for(const gap of [20,30,40,50]){
      const edge=axis===1?shelf.x:shelf.end;
      const x=edge-axis*(gap+18);
      if(x>width-18&&gap===50)continue; // final shelf has only 53 px of run-up
      const start=Math.min(width-18,x);
      const floor=Math.max(...w.beds.filter(b=>b.base===4&&b.end>start-13&&b.x<=start+13).map(b=>b.top));
      e.spawn([start,floor+1]);
      const rows=[];
      for(let t=-10;t<78;t++){
        const a=e.advance(1,{axis,jump:t===0,swim:t>=0&&t<hold,duck:false,aim:[edge,0],fire:false,slot:3});
        rows.push([t,...[0,1,2,3,4,8,9].map(i=>+a[i].toFixed(2))]);
        if(t%20===0)await new Promise(requestAnimationFrame);
      }
      runs.push({edge,axis,gap,hold,rows});
    }
    return runs;
  });
  const columns=['tickFromJump','x','y','vx','vy','pose','trapped','grounded'];
  let worst=0,stalls=0;
  for(const run of data){
    let streak=0;
    run.stall=0;
    for(const [t,x,y,vx,vy,,trapped] of run.rows){
      assert(!trapped&&Number.isFinite(x+y+vx+vy));
      const stopped=t>0&&Math.abs(x-run.edge)<13&&vx===0&&vy===0;
      streak=stopped?streak+1:0;
      run.stall=Math.max(run.stall,streak);
    }
    if(run.stall>=12)stalls++;
    worst=Math.max(worst,run.stall);
  }
  const summary={runs:data.length,stalls,worst};
  console.log(summary);
  fs.writeFileSync(process.argv[3]||'target/ledge.json',JSON.stringify({summary,columns,data})+'\n');
  // 200 ms of zero velocity while steering into an open shelf is a snag.
  assert.equal(stalls,0);
  for(const r of data)assert((r.rows.at(-1)[1]-r.edge)*r.axis>12,'No forward exit at '+r.edge);
} finally{await b.close()}
