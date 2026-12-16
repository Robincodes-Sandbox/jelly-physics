// A fixed play scale and a free, initially level surface. Distances in
// play pixels, time in ticks, velocities in m/s and energies in joules.
import {markers} from './markers.mjs';
import {setup,unpack} from './world.mjs';

export async function lake({base,d,items,countMarkers=false}){
  const mod=await import(new URL('viewer/gpu/jp_webgpu.js',base));
  await mod.default();
  let queue;
  const submit=GPUQueue.prototype.submit;
  GPUQueue.prototype.submit=function(...a){queue=this;return submit.apply(this,a)};
  const canvas=document.querySelector('canvas');
  const w=canvas.width=192*d,h=canvas.height=240*d;
  const scale=.0375,s=scale/d;
  const v=await mod.GpuView.create_sandbox(canvas,184,236,s,scale,125000);
  v.game_world(w,h);v.clear_air(true);v.set_lighting(false);v.set_smoothing_rule(0);
  v.present();
  const blank=await setup(v,queue);
  const ctx=document.createElement('canvas').getContext('2d');
  ctx.canvas.width=w;ctx.canvas.height=h;
  function image(){
    v.present();ctx.clearRect(0,0,w,h);ctx.drawImage(canvas,0,0);
    return ctx.getImageData(0,0,w,h).data;
  }
  window.runCase=async(c,pictures)=>{
    const {size,m,layers,length,side}=c;
    const span=[48,72,96][size],level=side?76:span+26;
    const start=level+span/2+12;
    const core=(span-4)**2;
    const rho=(core*items[m].rho+(span*span-core)*items.jelly.rho)/(span*span);
    const kg=rho*(span*d)**2*s**3;
    v.reset();v.load_setup_snapshot(blank);v.game_seed(467);v.set_pour_depth(false);
    v.set_hold_matter(true);v.set_settle_mode(false);
    const frames=[],shots={};
    for(let k=0;k<layers.length;k++){
      const y=i=>Math.round(4+(level-4)*i/layers.length)*d;
      v.paint(items[layers[k]].id,4*d,y(k),188*d,y(k+1));
    }
    // A held placement is uploaded in POUR_MAX chunks. Do not
    // record an incomplete reservoir as the initial energy datum.
    const initial=184*(level-4)*d*d;
    for(let i=0;i<Math.ceil(initial/65536);i++){
      v.frame(1,0,0,false,false,0,0,0,0);
      await queue.onSubmittedWorkDone();
    }
    if(c.shape!=='none'&&v.spawn_gelatin_sized(96*d,start*d,items[m].id,size)==null)throw Error('lake refused');
    v.set_hold_matter(false);
    const round=x=>+x.toFixed(5);
    let previous,peak=0;
    for(let t=0;t<=length;t++){
      // Inject a finite head once, after the initial impact.
      if(side&&t===100)v.paint(items.water.id,(side>0?4:148)*d,96*d,(side>0?44:188)*d,120*d);
      const begin=performance.now();
      if(t){
        v.sense();v.step(0,0,false,false,0,0,0,0);
        await queue.onSubmittedWorkDone();
        v.sense();
      }
      const ms=performance.now()-begin;
      if(v.failed()||v.substeps()>=v.substep_cap()||!(v.vmax()<40)||ms>1500)throw Error('unsafe lake frame '+t);
      const a=v.gelatin_state();
      const xy=Array.from(a.slice(8)).map(x=>x/d);
      let cubeK=0;
      if(previous&&xy.length)for(let j=0;j<xy.length;j++)cubeK+=kg/xy.length*((xy[j]-previous[j])*scale*60)**2;
      previous=xy;
      peak=Math.max(peak,cubeK);
      if(t%5!==0&&!pictures?.includes(t))continue;
      if(pictures?.includes(t)){
        v.present();ctx.clearRect(0,0,w,h);ctx.drawImage(canvas,0,0);
        shots[t]=ctx.canvas.toDataURL();
      }
      if(t%5!==0)continue;
      const {b,raw,np,row}=unpack(await setup(v,queue),c);
      if(!t&&np!==initial)throw Error('incomplete lake '+np+' of '+initial);
      const f=i=>b.getFloat32(i,true);
      const bins=Array.from({length:23},()=>[]);
      let K=0,U=0,poolMass=0,near=0,centre=0,flux=0;
      for(let j=0;j<np;j++){
        const i=raw+48*j,x=f(i)/scale,y=f(i+4)/scale;
        const vx=f(i+8),vy=f(i+12);
        // Slot one is water. Include the absorbed share in grain motion.
        const wet=b.getUint32(raw+48*np+4+16*j+4,true);
        const pore=wet>>>24===1?(wet&0xffffff)/8388608:0;
        const mass=1000*(1+f(i+36)+pore)*s**3;
        K+=.5*mass*(vx*vx+vy*vy);U+=mass*9.81*(y-4)*scale;poolMass+=mass;
        bins[Math.floor((x-4)/8)]?.push(y);
        if(Math.abs(x-96)<8){centre++;flux+=vx}
        if(Math.abs(x-96)<span/2)near++;
      }
      const profile=bins.map(col=>round(col.sort((a,b)=>b-a)[2*d*d]??4));
      const med=cols=>cols.sort((a,b)=>a-b)[3];
      const l=med(profile.slice(0,7)),r=med(profile.slice(-7));
      const y=a[3]/d;
      const top=Math.max(...xy.filter((_,j)=>j%2));
      const bottom=Math.min(...xy.filter((_,j)=>j%2));
      const cube=xy.length?{x:round(a[2]/d),y:round(y),top:round(top),bottom:round(bottom),
        strain:round(a[6]),area:round(a[4]/a[5]),immersion:round(((l+r)/2-bottom)/(top-bottom)),
        K:round(cubeK),U:round(kg*9.81*(y-4)*scale),peak:round(peak)}:null;
      frames.push({t,ms:round(ms),cube,profile,tilt:round(r-l),count:row.count,held:row.held,
        speed:row.speed,bursts:a[0],released:a[1],near,centre,vx:round(flux/Math.max(1,centre)),
        poolMass:round(poolMass),K:round(K),U:round(U),energy:round(K+U+(cube?cube.K+cube.U:0))});
      if(countMarkers)frames.at(-1).markers=markers(v,image,image(),w,h,d);
      peak=0;
    }
    return {c,d,frames,shots,rho,kg,scale};
  };
}
