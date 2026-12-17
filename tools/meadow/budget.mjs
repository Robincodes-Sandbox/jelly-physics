export async function record(){
  const {highlands}=await import('./highlands.js');
  const {e,tick,pause,world}=await lab(highlands(487),{manualFocus:true});
  const frames=[],debris=[];
  const {policy:q,ids}=e;
  const {height}=await import('./world.js');
  const parts=Array.from({length:144},(_,i)=>[ids.gravel,140+i%12,74+Math.floor(i/12),(i%12-5)*.2,1]);
  const enemy=q.body(parts);
  let last=0,prev=0,before=0;
  for(let t=0;t<1400;t++){
    let now=await pause();
    for(let waits=0;!e.ready();waits++){
      if(waits===80)throw Error('GPU readback timeout');
      now=await pause();
    }
    const move=Math.min(512,Math.max(0,Math.min(t-205,1360-t)*1.7));
    const y=height>144?Math.max(0,Math.min(288,Math.min(t-440,1150-t)*1.5)):0;
    const start=performance.now();
    q.focus(move,y,256,144);
    const policyMs=performance.now()-start;
    if(t===15)enemy.breakOff(24);
    if(t===50)enemy.breakOff();
    // An input flood spanning hot, wet and granular emissions. Production
    // all goes through the same admission path as the player stream.
    if(t>=180&&t<1130){
      const x=Math.floor(move)+88+Math.round(Math.sin(t/25)*42);
      const material=[ids.water,ids.gravel,ids.lava,ids.water][Math.floor(t/50)%4];
      for(let j=0;j<24;j++)q.pour(material,x+j%8,y+80+Math.floor(j/8),1,-3);
    }
    const a=tick({axis:t>185&&t<510?1:0,jump:t===244||t===388,swim:t%70<28});
    const {regions,changes,rejected,reserved,pending}=q.snapshot();
    if(t<160&&t%10===0)debris.push([t,enemy.remaining,pending,reserved,e.copy().length/5]);
    const regional=[];
    for(let i=1;i<regions.length;i+=8)regional.push([regions[i],regions[i+1],regions[i+6]]);
    if(t>0)frames.push([t,+(now-last).toFixed(3),+policyMs.toFixed(4),changes>prev,rejected,+a[0].toFixed(2),regions[0],regional]);
    await e.completed();
    last=now;prev=changes;
    before=Math.max(before,e.read().particles);
  }
  return {frames,debris,peak:before};
}
export function check({frames,debris,peak},assert){
  const p95=(rows,i)=>rows.map(r=>r[i]).sort((a,b)=>a-b)[Math.floor(rows.length*.95)];
  const warm=frames.filter(r=>r[3]),normal=frames.filter(r=>r[0]>35&&r[0]<180),abuse=frames.filter(r=>r[0]>400&&r[0]<1130);
  console.log({peak,normal:p95(normal,1),abuse:p95(abuse,1),promotions:warm.length,changeFrame:p95(warm,1),cost:p95(warm,2),denied:frames.at(-1)[4],debris:debris.at(-1)});
  assert(debris.some(([,live,pending,,n])=>live===120&&n+pending===24));
  assert(debris.some(([,live,pending,,n])=>!live&&!pending&&n===144));
  const lag=Math.max(...frames.map(r=>r[0]-r[6]));
  console.log('copy age',lag);
  assert(lag<=5);
  assert(peak<=18000&&frames.at(-1)[4]>0&&warm.length>=2);
  for(const stride of [1,2,4])assert(frames.some(r=>r[7].some(([n,,s])=>n>0&&s===stride)));
  assert(frames.every(r=>r[7].every(([n,active,stride])=>active<=n&&[1,2,4].includes(stride))));
}
