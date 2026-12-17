export async function record(){
  const {lavaSpring}=await import('./spring.js');
  const {GpuView,default:init}=await import('./gpu/jp_webgpu.js');
  await init();
  const field=Object.assign(document.createElement('canvas'),{width:256,height:144});
  const v=await GpuView.create_sandbox(field,248,140,.0375,.0375,16000);
  v.game_world(256,144);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  v.paint(ids.rock,24,4,32,65);
  v.paint(ids.rock,112,4,116,28);
  v.paint(ids.rock,185,4,192,52);
  v.paint(ids.lava,32,4,112,24);
  v.control_regions(256,144,8000);
  const update=lavaSpring((...args)=>v.control_port(...args),ids.lava,{x:32,y:4,crust:ids.basalt});
  const rows=[],frames=[];
  let prev=0,spill=0;
  const drop=Number(new URL(location.href).searchParams.get('duration')||7500);
  for(let t=0;t<drop+360;t++){
    if(t%2===0){
      const now=await new Promise(requestAnimationFrame);
      if(prev)frames.push([t,+(now-prev).toFixed(2)]);
      prev=now;
      v.sense();
    }
    if(t===drop&&!v.body(ids.steel,66,55,32,28,new Uint8Array(32*28).fill(1)))throw Error('drop');
    if(t%2===0&&v.copy_tick()>0){
      const copy=v.copy(),[n,drain]=update(copy);
      if(t%12===0){
      const levels=new Array(16).fill(0);
      spill=0;
      for(let j=0;j<copy.length;j+=5){
        const x=copy[j],y=copy[j+1];
        if(x>=32&&x<112){
          const col=Math.floor((x-32)/5);
          levels[col]=Math.max(levels[col],y);
        }else if(x>116)spill++;
      }
      levels.sort((a,b)=>a-b);
      rows.push([t,+levels[8].toFixed(2),n,spill,copy.length/5,+drain.toFixed(2),...v.control_read().slice(2,7)]);
      }
    }
    v.step(0,0,false,false,0,0,0,0);
    if(t%2===1)v.present();
    if(v.failed()||!(v.vmax()<40)||v.substeps()>=v.substep_cap())throw Error('unsafe tick '+t);
  }
  return {drop,rows,frames};
}
export function check({drop,rows,frames},assert){
  const steady=rows.filter(([t])=>t>=300&&t<drop),after=rows.filter(([t])=>t>=drop);
  const heights=steady.map(r=>r[1]),overflow=a=>Math.max(...a.map(r=>r[3]));
  const p95=(lo,hi)=>{const f=frames.filter(([t])=>t>=lo&&t<hi).map(r=>r[1]).sort((a,b)=>a-b);return f[Math.floor(.95*f.length)]};
  console.log(steady[0],steady.at(-1),after.at(-1));
  console.log(Math.min(...heights),Math.max(...heights),overflow(steady),overflow(after),p95(300,1500),p95(drop-1200,drop));
  assert(heights.every(y=>Math.abs(y-24)<=2)&&overflow(steady)===0&&overflow(after)>0);
  assert(p95(drop-1200,drop)<1.25*p95(300,1500)+2);
}
