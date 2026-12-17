// Repeat the spring test in the full world, with the real actor, region
// limits, camera focus and pacing. Use the GPU copy's own tick throughout.
export async function record(){
  const {e,tick,pause}=await lab({key:487,spawn:[45,52],beds:[{x:4,end:80,base:4,top:52}]});
  e.spring(88,4);
  const rows=[],frames=[],drop=7500;
  let last=-1,prev=0;
  for(let t=0;t<drop+360;t++){
    let now=await pause();
    while(!e.ready())now=await pause();
    if(prev)frames.push([t,+(now-prev).toFixed(3)]);
    if(t===drop&&!e.block(122,55))throw Error('Drop failed');
    tick({slot:3});
    const snapshot=e.policy.snapshot().regions;
    const sample=snapshot[0];
    if(sample>last&&sample>0){
      const p=e.copy(),levels=new Array(16).fill(0);
      let spill=0;
      for(let i=0;i<p.length;i+=5){
        const x=p[i],y=p[i+1];
        if(x>=88&&x<168){
          const col=Math.floor((x-88)/5);
          levels[col]=Math.max(levels[col],y);
        }else if(x>172)spill++;
      }
      levels.sort((a,b)=>a-b);
      rows.push([sample,+levels[8].toFixed(2),spill,p.length/5,snapshot[2],snapshot[4],snapshot[6],t-sample,+(now-prev).toFixed(3)]);
      last=sample;
    }
    prev=now;
  }
  return {drop,rows,frames};
}
export function check({drop,rows,frames},assert){
  const steady=rows.filter(([t])=>t>=300&&t<drop),after=rows.filter(([t])=>t>=drop);
  const h=steady.map(r=>r[1]);
  const max=(a,i)=>Math.max(...a.map(r=>r[i]));
  function p95(lo){
    const a=frames.filter(([t])=>t>=lo&&t<lo+1200).map(r=>r[1]).sort((x,y)=>x-y);
    return a[Math.floor(a.length*.95)];
  }
  const early=p95(300),late=p95(drop-1200);
  console.log({early,late,min:Math.min(...h),high:Math.max(...h),spill:max(steady,2),after:max(after,2),age:max(steady,7),end:steady.at(-1)});
  assert(h.every(y=>Math.abs(y-24)<=2)&&max(steady,2)===0&&max(after,2)>0);
  assert(steady.at(-1)[5]>2000&&max(steady,7)<=5&&late<early*1.25+2);
}
