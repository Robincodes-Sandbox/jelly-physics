// ADR 0143. A real player and enemy masks on the same grid as the environment.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
import { mkdir,writeFile } from 'node:fs/promises';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [url,out='target/robots',...only]=process.argv.slice(2);
await mkdir(out,{recursive:true});
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const failures=[];
try{
  for(const name of only.length?only:['workshop','patrol','walker','drone','wall','knock','target','air-target','lava','save','walker-2x']){
    const p=await browser.newPage({ignoreHTTPSErrors:true});
    p.on('pageerror',e=>failures.push(e.message));
    p.on('console',e=>{if(/rust panic|device lost|\[Invalid |While validating/i.test(e.text()))failures.push(e.text().slice(0,120));});
    const source=new URL('?robot-check',url).href;
    await p.route(source,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
    await p.goto(source);
    const {frames,...result}=await p.evaluate(run,{name,url});
    for(const [t,png] of Object.entries(frames))await writeFile(out+'/'+name+'-'+t+'.png',Buffer.from(png.split(',')[1],'base64'));
    console.log(name,JSON.stringify(result));
    if(result.bad.length)failures.push(name+' '+result.bad.join(', '));
    await p.close();
  }
}finally{await browser.close();}
assert.deepEqual(failures,[]);

async function run({name,url}){
  const mod=await import(new URL('viewer/gpu/jp_webgpu.js',url));
  await mod.default();
  const c=document.querySelector('canvas'),d=name.endsWith('-2x')?2:1;
  const w=c.width=384*d,h=c.height=216*d;
  const submit=GPUQueue.prototype.submit;
  let queue;
  GPUQueue.prototype.submit=function(...a){queue=this;return submit.apply(this,a);};
  const v=await mod.GpuView.create_sandbox(c,376,212,.015/d,.015,65000*d*d);
  v.game_world(w,h);v.set_lighting(false);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  const bad=[],frames={};
  const check=(yes,msg)=>{if(!yes)bad.push(msg);};
  const walker=name.startsWith('walker');
  const group=['workshop','patrol','save'].includes(name);
  if(group){
    const {layPlayground}=await import(new URL('viewer/playgrounds.js',url));
    layPlayground('@workshop',v,w,h,4*d);
  }else{
    v.paint(ids.rock,4*d,4*d,380*d,20*d);
    if(v.spawn_runner(75*d,38*d)==null)throw Error('player placement');
    if(name==='wall')v.paint(ids.rock,163,20,172,180);
    const air=name==='drone'||name==='air-target';
    const place=()=>v.spawn_robot(air?1:0,245*d,(air?126:36)*d);
    if(place()==null)throw Error('robot placement');
    check(place()==null,'duplicate robot accepted');
    if(name==='lava')v.paint(ids.lava,207,20,284,68);
  }
  const first=v.robot_state();
  check(group?first.length>=3*8:first.length===8,'initial count');
  if(group)check(first[1]!==first[9]||first[1]!==first[17],'missing type');
  if(name==='save'){
    for(let i=0;i<24;i++){v.sense();v.step(0,0,false,false,0,0,0,0);await queue.onSubmittedWorkDone();}
    const saved=v.robot_state();
    let bytes;
    for(let i=0;i<120&&!bytes;i++){v.request_setup_snapshot();bytes=v.take_setup_snapshot();await new Promise(requestAnimationFrame);}
    check(bytes?.length>0,'save');
    v.reset();check(!v.robot_state().length,'reset');
    v.load_setup_snapshot(bytes);
    const loaded=v.robot_state(); // Reload allocates fresh body IDs.
    check(saved.length===loaded.length&&saved.every((x,i)=>i%8===0||Math.abs(x-loaded[i])<.01),'restored poses');
  }
  let closest=500,far=0,peak=0,hit=0,fallen=0,lowest=200;
  const duration=name==='patrol'?360:group?85:walker||name==='drone'?325:name==='wall'?225:160;
  for(let t=0;t<duration;t++){
    const before=v.robot_state();
    const on=(name.endsWith('target')||name==='knock')&&t>=10&&t<130&&before.length>0;
    if(name==='knock'){v.runner_hose(ids.water);v.runner_hose_pressure(120000);}
    v.runner_input(0,false,false,before[2]??240,(before[3]??20)+10*d,!!on,name.endsWith('target')?4:5);
    v.sense();v.step(0,0,false,false,0,0,0,0);
    let timeout;
    try{await Promise.race([queue.onSubmittedWorkDone(),new Promise((_,no)=>{timeout=setTimeout(()=>no(Error('GPU stalled')),1500);})]);}
    finally{clearTimeout(timeout);}
    const a=v.robot_state(),r=v.runner_state();
    peak=Math.max(peak,v.vmax(),v.body_speed());
    if(v.failed()||peak>=30||v.substeps()>=v.substep_cap()||!a.every(Number.isFinite)||!r.length)throw Error('unsafe frame '+t);
    if(a.length){
      closest=Math.min(closest,(a[2]-r[0])/d);
      far=Math.max(far,a[2]/d);
      lowest=Math.min(lowest,a[3]/d);
      if(a[6]<100)hit++;
    }else if(!fallen)fallen=t;
    if([1,43,81,155,240].includes(t)){
      v.present();
      const f=document.createElement('canvas');f.width=w;f.height=h;
      f.getContext('2d').drawImage(c,0,0);frames[t]=f.toDataURL();
    }
  }
  const a=v.robot_state(),hp=v.runner_state()[5];
  if(name==='patrol')check(hp<100&&a.length>=16,'patrol never made contact');
  else if(group)check(a.length===first.length&&hp===100,'unsafe start');
  if(walker||name==='drone')check(closest>0&&closest<28&&hp<100&&a.length===8&&lowest>=19,'no contact or tunnelling');
  if(name==='wall')check(closest>94&&hp===100&&far<=246,'through wall');
  if(name.endsWith('target')||name==='lava')check(hit>0&&fallen>0&&!a.length,'no defeat');
  if(name==='knock')check(far>252,'no jet recoil');
  return {bad,frames,peak,hp,closest,far,lowest,hit,fallen,count:a.length/8};
}
