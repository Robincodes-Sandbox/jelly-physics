export async function record(){
  const {highlands}=await import('./highlands.js');
  const start=performance.now();
  const {e,tick,pause,survey}=await lab(highlands(487));
  const setupMs=performance.now()-start;
  const initial=survey(),rows=[];
  for(let t=0;t<800;t++){
    await e.completed();
    while(!e.ready())await pause();
    const a=tick({slot:3,aim:[110,5],fire:t===600,pressed:t===600});
    const {particles}=e.read();
    const copy=e.copy();
    const loose={};
    for(let k=4;k<copy.length;k+=5)loose[copy[k]]=(loose[copy[k]]||0)+1;
    rows.push([t,particles,copy.length/5,a[0],a[1],a[5],loose]);
  }
  const final=survey();
  return {setupMs,initial,final,rows,ids:e.ids};
}
export function check({initial,final,rows},assert){
  const cut=final.changed;
  console.log(initial,rows.at(-1),cut.length,cut.slice(0,3));
  assert(initial.total===initial.intact&&initial.total===Object.values(initial.counts).reduce((a,b)=>a+b));
  assert(['sod','packed soil','rock','packed gravel','packed sand','steel','wood','brick'].every(k=>initial.counts[k]>0)&&rows.slice(0,600).every(r=>!r[1]&&!r[2]));
  assert(cut.length>0&&cut.every(([x,y])=>x>40&&x<101&&y>=20&&y<=54));
  assert.equal(cut.length,rows.at(-1)[2]);
  assert.equal(initial.total,final.intact+cut.length);
}
