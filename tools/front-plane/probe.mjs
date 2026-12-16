import {markers} from './markers.mjs';
import Verifiable from './verify.mjs';
import {setup,unpack,loadPulse,moveBody,legacy} from './world.mjs';
import {sample,transport} from './raster.mjs';
import {scene,advance} from './scenes.mjs';

// Test-only comparison. Draw the very same particles with the two
// contact dispatches disabled. No solver step between the two pictures.
function pairedDraw(){
  const proto=GPUComputePassEncoder.prototype;
  const {setPipeline,dispatchWorkgroups}=proto;
  let omit=false,which,skipped=[];
  proto.setPipeline=function(p){which=p.label;return setPipeline.call(this,p)};
  proto.dispatchWorkgroups=function(...a){
    if(omit&&(which==='contact_fill'||which==='contact_snapshot')){skipped.push(which);return}
    return dispatchWorkgroups.apply(this,a);
  };
  return draw=>{
    skipped=[];omit=true;
    try{return draw()}
    finally{
      omit=false;
      if(skipped.join()!=='contact_snapshot,contact_fill')throw Error('unexpected passes '+skipped);
    }
  };
}

export async function init({base,d,items,play=.015,meter=true,paths=false,inspect=false,countMarkers=false,contacts=false}){
  const previous=contacts?pairedDraw():null;
  const masks=paths?(await import('./paths.mjs')).watchMasks(d):null;
  const read=meter?(await import('./ledger.mjs')).watchTransfers():null;
  const mod=await import(new URL('viewer/gpu/jp_webgpu.js',base));
  await mod.default();
  let queue;
  const submit=GPUQueue.prototype.submit;
  GPUQueue.prototype.submit=function(...a){queue=this;return submit.apply(this,a)};
  const canvas=document.querySelector('canvas');
  const w=canvas.width=192*d,h=canvas.height=124*d;
  const ctx=document.createElement('canvas').getContext('2d',{willReadFrequently:true});
  ctx.canvas.width=w;ctx.canvas.height=h;
  const v=await mod.GpuView.create_sandbox(canvas,184,120,play/d,play,76000);
  v.game_world(w,h);v.clear_air(true);v.set_lighting(false);v.set_smoothing_rule(0);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  for(const [k,m] of Object.entries(items))if(ids[k]!==m.id)throw Error('material mismatch '+k);
  v.present();
  const blank=await setup(v,queue);
  const log=Verifiable?new Verifiable('front-plane'):null;
  function image(){
    v.present();ctx.clearRect(0,0,w,h);ctx.drawImage(canvas,0,0);
    return ctx.getImageData(0,0,w,h).data;
  }
  const snap=()=>setup(v,queue);
  const paint=(name,...r)=>v.paint(ids[name],...r.map(x=>Math.round(x*d)));
  const erase=(...r)=>v.erase(...r.map(x=>Math.round(x*d)));
  async function step(n=1,steam=false){
    v.sense();
    const before=v.ticks(),start=performance.now();
    if(steam)v.frame(n,steam*d,99*d,true,false,8*d,ids.steam,0,0);
    else v.frame(n,0,0,false,false,0,0,0,0);
    let timer;
    try{await Promise.race([queue.onSubmittedWorkDone(),new Promise((_,fail)=>{timer=setTimeout(()=>fail(Error('GPU timeout')),1800)})]);}
    finally{clearTimeout(timer)}
    const elapsed=performance.now()-start;
    if(v.failed()||v.ticks()-before!==n||v.substeps()>=v.substep_cap()||!(v.vmax()<40)||elapsed>1500)
      throw Error('frame safety '+[v.ticks(),v.vmax(),v.substeps(),elapsed]);
    return +elapsed.toFixed(3);
  }
  const execute=async(c,open,pictures)=>{
    v.reset();v.load_setup_snapshot(blank);v.game_seed(c.seed??123);v.set_hold_matter(true);v.set_spawn_temperature(NaN);
    v.set_pour_depth(false);v.set_settle_mode(c.op==='sleep');
    log?.clear(); log?.event('start',{...c,open,d});
    const s={v,w,h,d,c,items,open,ids,paint,erase,snap,step,image,loadPulse,moveBody,legacy,log};
    await scene(s);
    if(c.shape==='wide'&&canvas.getBoundingClientRect().width*182/192<=innerWidth)throw Error('body fits viewport');
    const track=read&&(c.kind==='contact'||c.kind==='change')&&c.key!=='reset-source';
    const input=track?{...unpack(await snap(),c).row,transfer:await read()}:null;
    const frames=[],shots={};
    for(let t=0;t<s.length;t++){
      const ticks=await advance(s,t);
      const ms=await step(ticks,s.steam?(c.sourceX??84):false);
      // A setup request discards a pending sense copy. Let the game
      // consume it first so events, actors and loose contacts are real.
      if(['change','contact','move','pour','through'].includes(c.kind))v.sense();
      const img=image();
      const bytes=await snap();
      const state=unpack(bytes,c);
      const {row}=state;
      if(c.kind==='flow'||c.kind==='through'){
        Object.assign(row,transport(s,state,img));
        if(masks&&!open)row.grid=await masks();
        if(!open&&c.shape==='chamber'&&v.gelatin_state().length<9)throw Error('missing chamber');
        if(!open&&c.shape==='runner'&&!v.runner_state().length)throw Error('missing runner');
      }
      const raster=sample(s,img,t);
      const a=v.runner_state();
      if(c.shape==='chamber'&&!open)row.chamber=Array.from(v.gelatin_state().slice(0,8));
      if(a.length)row.player=[a[0]/d,a[1]/d,a[9],a[10],a[4],a[13]];
      if(s.blob!=null)row.blob=Array.from(v.entity_pose_v1(s.blob)).slice(0,2).map(x=>x/d);
      if(s.c.op==='sleep')row.sleep=Array.from(v.settle_counts());
      if(s.c.kind==='change')row.events=JSON.parse(v.explosives_stats());
      if(track){
        if(!t)row.input=input;
        const {kg,whole,ratio,...transfer}=await read();
        if(kg!==input.transfer.kg)throw Error('air units changed');
        row.transfer=transfer;
      }
      const frame={t,ticks,tick:v.ticks(),ms,...row,...raster};
      if(!(row.speed<40))throw Error('velocity guard '+row.speed);
      frames.push(frame);
      log?.state('tick',v.ticks());log?.perf('frame',ms,'ms');
      if(pictures?.includes(t)){
        shots[t]=ctx.canvas.toDataURL();
        if(inspect){
          // Preserve the same-tick JPS1 centres in native canvas coordinates.
          // No further render or GPU readback is needed.
          const {b,raw,np,pixel}=state;
          frame.centres=Array.from({length:np},(_,j)=>{
            const i=raw+48*j;
            return [Math.floor(b.getFloat32(i,true)/pixel),h-1-Math.floor(b.getFloat32(i+4,true)/pixel),b.getUint16(i+32,true)];
          });
          const tick=v.ticks();
          if(previous){
            const old=previous(image);
            shots[t+'-prior']=ctx.canvas.toDataURL();
            const {gaps,missing,supported}=sample(s,old,t);
            frame.prior={gaps,missing,supported,markers:markers(v,()=>previous(image),old,w,h,d)};
            v.set_inspection(31);
            previous(image);
            shots[t+'-prior-all']=ctx.canvas.toDataURL();
            v.set_inspection(0);
          }
          for(const [name,mask] of Object.entries({all:31,holes:1,seams:2,strands:4,specks:8,gaps:16,depth:32})){
            v.set_inspection(mask);
            image();
            shots[t+'-'+name]=ctx.canvas.toDataURL();
          }
          v.set_inspection(0);
          image();
          if(v.ticks()!==tick||ctx.canvas.toDataURL()!==shots[t])throw Error('inspection changed the frame');
        }
      }
      if(countMarkers&&!open)frame.markers=markers(v,image,img,w,h,d);
      s.last=bytes;
    }
    return {frames,shots};
  };
  window.runCase=async(c,shots)=>{
    if(c.kind==='reset')await execute({key:'reset-source',kind:'change',shape:'ring',m:'c4'},false);
    const control=['single','reset'].includes(c.kind)?null:await execute(c,true);
    const actual=await execute(c,false,shots);
    return {c,d,control:control?.frames,frames:actual.frames,shots:actual.shots};
  };
}
