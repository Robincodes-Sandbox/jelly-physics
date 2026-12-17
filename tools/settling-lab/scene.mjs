import init,{GpuView} from './jp_webgpu.js';
import {measure,maskSleep} from './stats.mjs';

const width=160,height=124,s=.0375,wall=4,capacity=12000;
const stride=4; // one 15 Hz film, with and without presenting
const gpuDeadlineMs=1500,maxSpeed=40;
const scenarios={
  sand:{name:'Sand pour',material:'sand',tap:8,end:180},
  water:{name:'Water pour',material:'water',tap:16,end:180},
  lava:{name:'Lava fall and drain',material:'lava',end:180,stock:64*18},
  collapse:{name:'Undercut sand shelf',material:'sand',end:60,stock:32*22},
  explosion:{name:'Grenade in sand',material:'sand',end:60,stock:152*16}
};
async function join(v){
  let timer;
  try{
    await Promise.race([v.completed(),new Promise((_,reject)=>{
      timer=setTimeout(()=>reject(Error('GPU stalled')),gpuDeadlineMs);
    })]);
  }finally{clearTimeout(timer)}
}
export async function run(key,draw){
  await init();
  const canvas=Object.assign(document.querySelector('canvas'),{width,height});
  const v=await GpuView.create_sandbox(canvas,width-2*wall,height-wall,s,s,capacity);
  try{
    v.game_world(width,height);
    v.game_seed(499);
    if(!v.clear_air(true))throw Error('No alpha canvas');
    const film=Object.assign(document.createElement('canvas'),{width,height});
    const ctx=film.getContext('2d',{willReadFrequently:true});
    let lastImage;
    const rows=JSON.parse(v.materials());
    const ids=Object.fromEntries(rows.map(m=>[m.name,m.id]));
    const kg=Object.fromEntries(rows.map(m=>[m.id,m.density*s**3]));
    const {name,material,tap,end,stock=0}=scenarios[key];
    const id=ids[material];
    const hz=Math.round(1/v.tick_s());
    if(hz!==60)throw Error('Review scene timing at new step rate');
    const frames=[],events=[];
    let previous=performance.now();
    if(key==='lava'){
      v.paint(ids.rock,40,4,48,45);
      v.paint(ids.rock,112,4,120,45);
      v.paint(id,48,4,112,22);
      if(!v.control_regions(width,height,capacity))throw Error('No port support');
    }
    if(key==='collapse'){
      v.paint(ids.rock,46,42,114,46);
      v.paint(id,64,46,96,68);
    }
    if(key==='explosion'){
      v.paint(id,4,4,156,20);
      v.set_charge(32);
    }
    let prior;
    // Readback of depth exports is collected at the beginning of the next step.
    // That extra step also flushes the last sampled frame.
    const ticks=end+(key==='explosion'?10:8)*hz;
    for(let t=1;t<=ticks+1;t++){
      if(key==='collapse'&&t===end){
        const p=v.copy();
        let overlap=0;
        for(let i=0;i<p.length;i+=5)if(p[i]>=46&&p[i]<114&&p[i+1]>=42&&p[i+1]<46)overlap++;
        events.push({tick:t,previous:v.copy_tick(),overlap,count:p.length/5});
        v.erase(46,42,114,46);
      }
      if(key==='explosion'){
        if(t===end)v.fire(JSON.parse(v.guns()).findIndex(g=>g.name==='launcher'),80,76,-Math.PI/2);
        const a=v.fly();
        const i=2+a[1]*5;
        if(a[i]===2)events.push({tick:t,x:a[i+1],y:a[i+2],joules:a[i+4],thrown:a[i+13]});
      }
      if(key==='lava'){
        const rate=t<=end?30:0;
        if(!v.control_port(0,id,62,50,rate)||!v.control_port(1,id,50+(Math.floor(t/2)*17)%60,5,-rate))throw Error('Invalid port');
      }
      v.step(80,42,!!tap&&t<=end,false,tap||0,id,0,0);
      if(prior?.tick===t-1){
        prior.depth=v.depth_outflow(id);
        prior.settled=Number(v.settled());
        if(v.particles()!==prior.n)throw Error('Tally and particle copy disagree at '+prior.tick);
      }
      if(v.failed()||!(v.vmax()<maxSpeed)||v.substeps()>=v.substep_cap())throw Error('Guard '+[key,t,v.failed(),v.vmax(),v.substeps()]);
      if(!v.request_print())throw Error('Particle slot busy');
      const sample=t%stride===0&&t<=ticks;
      let image='',shimmer=0;
      if(sample&&draw){
        v.present();
        ctx.drawImage(canvas,0,0);
        const pixels=ctx.getImageData(0,0,width,height).data;
        if(lastImage)for(let i=0;i<pixels.length;i+=4){
          let delta=0;
          for(let j=i;j<i+4;j++)delta=Math.max(delta,Math.abs(pixels[j]-lastImage[j]));
          if(delta>=8)shimmer++;
        }
        lastImage=pixels;
        image=canvas.toDataURL('image/png');
        ctx.clearRect(0,0,width,height);
      }
      await join(v);
      // Ingest for gameplay and obtain another observation of this exact tick.
      v.sense();
      await join(v);
      const [tick,n,asleep,moving,,mean,,p99,peak]=v.take_motion().split(' ').map(Number);
      if(tick!==t||v.copy_tick()!==t||!(peak<maxSpeed))throw Error('Stale or unsafe feedback '+[key,t,tick,peak]);
      if(!sample)continue;
      const p=v.copy();
      if(p.length!==5*n)throw Error('Unmatched copies');
      if(!v.request_print())throw Error('Hash slot busy');
      await join(v);
      const hash=v.take_print();
      if(!hash.startsWith(t+' '+n+' '))throw Error('Stale hash');
      if(asleep){
        if(!v.request_setup_snapshot())throw Error('Snapshot slot busy');
        await join(v);
        maskSleep(v.take_setup_snapshot(),p,asleep);
      }
      const stats=measure(p,kg,{s,width,height,wall,key},prior);
      const controls=v.control_read();
      const emitted=tap?tap*Math.floor(Math.min(t,end)/Math.sqrt(s/.015)):controls[4]||0;
      if(prior)delete prior.hist;
      const now=performance.now();
      prior={tick:t,wallMs:+(now-previous).toFixed(2),time:+(t*1000/hz).toFixed(4),dt:1000*stride/hz,shimmer,steps:stride,image,hash,n,asleep:n?+(asleep*100/n).toFixed(5):0,
        moving,mean,p99,peak,emitted,requests:controls[6]||0,...stats};
      frames.push(prior);
      previous=now;
    }
    delete prior.hist;
    return {version:1,key,name,material,width,height,pixelM:s,hz,fps:hz/stride,end,stock,events,frames};
  }finally{v.free()}
}
