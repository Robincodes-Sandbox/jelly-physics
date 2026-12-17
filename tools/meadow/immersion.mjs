export async function record(){
  const {nozzle,defaults}=await import('./water.js');
  const {GpuView,default:init}=await import('./gpu/jp_webgpu.js');
  await init();
  const runs=[];
  const d=1;
  for(const settings of [{width:1,speed:7.5,drag:1.1,full:.55},defaults]){
    const canvas=Object.assign(document.createElement('canvas'),{width:180*d,height:144*d});
    const v=await GpuView.create_sandbox(canvas,172,140,.0375/d,.0375,24000);
    v.game_world(180*d,144*d);
    const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
    v.control_regions(180*d,144*d,22000);
    v.control_motion(ids.water,settings.drag,settings.full);
    v.paint(ids.rock,128*d,4*d,140*d,144*d);
    v.paint(ids.water,4*d,4*d,128*d,19*d);
    const spray=nozzle(),rows=[];
    let n=0,end=0,last=-1,prior=0;
    const target=240*d*d;
    for(let t=0;t<600;t++){
      if(t%2===0){
        const now=await new Promise(requestAnimationFrame);
        v.sense();
        const sample=v.copy_tick();
        if(sample!==last&&sample>0){
          const p=v.copy(),peaks=new Array(12).fill(0);
          let rebound=0,top=0,total=0,grains=0,grainY=0;
          for(let i=0;i<p.length;i+=5){
            const x=p[i]/d,y=p[i+1]/d;
            if(p[i+4]===ids.gravel){grains++;grainY+=y;continue}
            if(x>108&&y>36)rebound=Math.max(rebound,-p[i+2]);
            top=Math.max(top,y);
            const col=Math.min(11,Math.floor((x-4)/10.4));
            if(col>=0)peaks[col]=Math.max(peaks[col],y);
            total+=Math.hypot(p[i+2],p[i+3]);
          }
          rows.push([sample,...[top,rebound,Math.max(...peaks)-Math.min(...peaks),total/(p.length/5-grains),p.length/5,now-prior,grains,grains?grainY/grains:0].map(z=>+z.toFixed(4))]);
          last=sample;
        }
        prior=now;
      }
      if(n<target){
        const emitted=spray((...args)=>n<target&&v.control_emit(ids.water,...args)&&++n,settings,96*d,54*d,0,d);
        if(emitted)end=t;
      }
      if(t===120)v.paint(ids.gravel,50*d,76*d,60*d,82*d);
      v.step(0,0,false,false,0,0,0,0);
      if(t%2)v.present();
      await v.completed();
      if(v.failed()||v.substeps()>=v.substep_cap()||!(v.vmax()<40))throw Error('unstable '+t);
    }
    runs.push({d,settings,n,end,rows});
    v.free();
  }
  return runs;
}
export function check(runs,assert){
  for(const r of runs){
    const h=r.rows.filter(a=>a[0]>r.end);
    const steady=h.find((a,i)=>h.at(-1)[0]-a[0]>=60&&h.slice(i).every(b=>b[3]<=2));
    const rebound=Math.max(...r.rows.map(a=>a[2]));
    const top=Math.max(...r.rows.map(a=>a[1]));
    const frames=h.map(a=>a[6]).sort((a,b)=>a-b);
    console.log(r.settings.drag,r.d,r.settings.width,'rebound',rebound,'top',top,'quiet',steady?.[0]-r.end,'p95',frames[Math.floor(.95*frames.length)],'end',h.at(-1));
    assert.equal(r.n,240*r.d*r.d);
    assert(h.at(-1)[0]>380);
    assert.equal(h.at(-1)[5],2160*r.d*r.d);
    assert(h.at(-1)[7]===60&&h.at(-1)[8]<12);
    if(r===runs.at(-1)){
      assert(steady&&top<55&&rebound<1);
      assert(h.slice(-31).every(a=>a[4]<.025));
    }
  }
}
