import {chromium} from 'playwright';
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const p=await b.newPage({viewport:{width:1280,height:720}});
p.on('pageerror',e=>console.error(e.message));
p.on('console',m=>{if(m.type()==='error')console.error(m.text().slice(0,300))});
import assert from 'node:assert/strict';
const url=process.argv[2]||'http://127.0.0.1:8796/b/feat-game-engine/game/';
try{
  await p.goto(new URL('world.js',url).href);
  const result=await p.evaluate(async()=>{
    const {connect}=await import('./engine.js'),{generate,seed,width,height,wall}=await import('./world.js');
    const {anchor}=await import('./terrain.js');
    const canvas=()=>Object.assign(document.createElement('canvas'),{width,height});
    const w=generate(seed),e=await connect(canvas(),canvas(),seed);
    const survey=anchor(w,e);
    e.spawn(w.spawn);
    const start=e.read(),before=survey();
    const idle={axis:0,jump:false,swim:false,duck:false,aim:[180,45],fire:false,slot:3};
    let peak=start.particles;
    for(let i=0;i<200;i++){
      e.advance(3,idle);
      peak=Math.max(peak,e.read().particles);
      if(i%10===0)await new Promise(requestAnimationFrame);
    }
    const rest=survey(),atRest=e.read().tick;

    // Match the public Workshop runner directly on the same beds, tick for tick.
    const {GpuView,default:init}=await import('../viewer/gpu/jp_webgpu.js');
    await init();
    const ref=await GpuView.create_sandbox(canvas(),width-2*wall,height-wall,.0375,.0375,65536);
    ref.game_world(width,height);
    ref.game_seed(seed);
    const id=Object.fromEntries(JSON.parse(ref.materials()).map(m=>[m.name,m.id]));
    anchor(w,{fill:(name,...r)=>ref.paint(id[name],...r)});
    ref.spawn_runner(w.spawn[0],w.spawn[1]+18);
    // Compare identical inputs at the boundary with the shared runner.
    const {jumpInput}=await import('./jump.js'),controls=jumpInput();
    const compare=120;
    for(let i=0;i<compare;i++){
      const axis=i<50?1:i<100?-1:0,jump=i===20,swim=i>=20&&i<33;
      ref.sense();
      const [edge,sustain]=controls(ref.runner_state(),jump,swim);
      ref.runner_swim(sustain);
      ref.runner_input(axis,edge,false,...idle.aim,false,3);
      ref.frame(1,0,0,false,false,0,0,0,0);
      const a=e.advance(1,{...idle,axis,jump,swim}),r=ref.runner_state();
      if([0,1,2,3,5,8,9,10].some(k=>a[k]!==r[k]))throw Error('Runner mismatch at '+i);
    }
    return {spawn:start.particles,peak,atRest,cells:before.total,initial:before.intact,rest:rest.intact,compare};
  });
  console.log(result);
  assert.equal(result.peak,0);
  assert.equal(result.atRest,600);
  assert(result.cells>0&&result.initial===result.cells&&result.rest===result.cells);
}finally{await b.close()}
