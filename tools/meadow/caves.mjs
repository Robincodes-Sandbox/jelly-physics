export async function record(){
  const {world,e,survey,tick,pause}=await lab();
  let a=e.read().player;
  const rows=[];
  for(const axis of [1,-1]){
    let hold=0;
    for(let t=0;t<650;t++){
      const jump=a[9]&&a[1]<30&&world.pits.some(p=>Math.abs(a[0]-(axis===1?p.right:p.left))<25);
      if(jump)hold=19;
      a=tick({axis,jump,swim:hold-->0});
      rows.push([axis,...[0,1,5,9].map(i=>+a[i].toFixed(2)),+jump]);
      if(t%15===0)await pause();
      if(axis===1?a[0]>738:a[0]<35)break;
    }
  }
  const floors=world.beds.filter(b=>!b.roof);
  const clearance=Math.min(...world.beds.filter(b=>b.roof).map(b=>b.base-floors.find(f=>f.x===b.x).top));
  return {rows,pits:world.pits,clearance,loose:e.read().particles,intact:survey().changed.length===0};
}
export function check({rows,pits,clearance,loose,intact},assert){
  for(const axis of [1,-1]){
    const leg=rows.filter(r=>r[0]===axis);
    console.log(axis,leg.length,leg.at(-1),leg.filter(r=>r[5]).length,clearance);
    assert(axis===1?leg.at(-1)[1]>738:leg.at(-1)[1]<35);
    for(const pit of pits)assert(leg.some(([,x,y,,g])=>g&&y<30&&x>=pit.left&&x<=pit.right));
  }
  assert(clearance>40&&loose===0&&intact&&rows.every(r=>r[3]>0));
}
