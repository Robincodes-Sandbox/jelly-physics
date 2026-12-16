// ADR 0159. 600 continuous player ticks per bed. Coordinates in play pixels.
import {chromium} from 'playwright';
import {mkdir,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const [url,dir,...only]=process.argv.slice(2);
await mkdir(dir,{recursive:true});
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const bad=[];
try {
  for(const d of [1,2])for(const surface of only.length?only:['rock','sand','fresh']){
    const p=await b.newPage(),key=surface+'-'+d;
    p.on('pageerror',e=>bad.push(e.message));
    p.on('console',m=>{if(/While validating|device lost|rust panic/i.test(m.text()))bad.push(m.text().slice(0,200))});
    const src=new URL('?stride',url).href;
    await p.route(src,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
    await p.goto(src);
    const rows=await p.evaluate(walk,{url,d,surface});
    await p.close();
    assert.equal(rows.length,601);
    const dy=[],dx=[],dev=[],horizontal=[],turns=[];
    for(let i=1;i<rows.length;i++){
      const [tick,x,y,vx,,dir]=rows[i],a=rows[i-1];
      assert.equal(tick,a[0]+1);
      const step=y-a[2];
      dx.push(Math.abs(x-a[1]));
      dy.push(Math.abs(step));
      horizontal.push(Math.abs(x-a[1]-vx/(60*.0375)));
      if(i>1){
        dev.push(Math.abs(step-(a[2]-rows[i-2][2])));
        if(dir!==a[5])turns.push(i);
      }
    }
    const num=x=>+x.toFixed(5);
    const ys=rows.map(r=>r[2]);
    const summary={maxDy:num(Math.max(...dy)),p95:num([...dy].sort((a,b)=>a-b)[569]),
      over:dy.filter(y=>y>1).length,maxDx:num(Math.max(...dx)),maxXError:num(Math.max(...horizontal)),
      maxDeltaDy:num(Math.max(...dev)),rise:num(Math.max(...ys)-Math.min(...ys)),
      travel:num(dx.reduce((s,x)=>s+x)),turns:turns.length,ground:rows.slice(1).filter(r=>r[6]).length};
    console.log(key,summary);
    await writeFile(dir+'/'+key+'.json',JSON.stringify({surface,d,summary,columns:['tick','x','y','vxMps','vyMps','direction','grounded'],rows})+'\n');
    if(summary.over||summary.maxXError>1||summary.travel<750||summary.turns<3||summary.ground<450||
        (surface==='fresh'&&summary.rise<6))bad.push(key);
  }
}finally{await b.close()}
assert.deepEqual(bad,[]);

async function walk({url,d,surface}){
  const mod=await import(new URL('viewer/gpu/jp_webgpu.js',url));await mod.default();
  let queue;
  const submit=GPUQueue.prototype.submit;
  GPUQueue.prototype.submit=function(...a){queue=this;return submit.apply(this,a)};
  const canvas=document.querySelector('canvas');
  canvas.width=240*d;canvas.height=156*d;
  const v=await mod.GpuView.create_sandbox(canvas,232,152,.0375/d,.0375,37000*d*d);
  v.game_world(canvas.width,canvas.height);v.game_seed(478);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  v.paint(ids.rock,4*d,4*d,236*d,16*d);
  if(v.spawn_runner(26*d,62*d)==null)throw Error('runner');
  if(surface==='sand')v.paint(ids.sand,4*d,16*d,236*d,38*d);
  const rows=[];
  let dir=0;
  for(let t=-85;t<600;t++){
    v.sense();
    if(t>=0){
      const x=v.runner_state()[0]/d;
      if(t===0||x<=26)dir=1;
      if(x>=214)dir=-1;
    }
    v.runner_input(dir,false,false,(dir<0?6:234)*d,36*d,false,5);
    const pour=surface==='fresh'&&t< -5;
    const start=performance.now();
    v.step((125+(t+45)*.85)*d,94*d,pour,false,pour?24*d:0,ids.sand,0,0);
    await queue.onSubmittedWorkDone();
    if(v.failed()||!(v.vmax()<30)||v.substeps()>=v.substep_cap()||performance.now()-start>1500)throw Error('unsafe frame '+t);
    if(t>=-1){
      const a=v.runner_state();
      if(!a.length||!(a[5]>0))throw Error('player lost');
      rows.push([v.ticks(),a[0]/d,a[1]/d,a[2],a[3],dir,a[9]]);
    }
  }
  return rows;
}
