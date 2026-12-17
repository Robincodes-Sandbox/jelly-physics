export const screenWidth=256, width=3*screenWidth, height=144, wall=4;
export const seed=487;

export function randomStream(key) {
  let n=key>>>0;
  return ()=>((n=(Math.imul(n,1664525)+1013904223)>>>0)/4294967296);
}

// Each step fits the runner's normal four-pixel step. Keep both ends level.
export function generate(key) {
  const random=randomStream(key);
  const beds=[];
  let top=52, target=top;
  for(let x=wall;x<width-wall;x+=10){
    if(x>=104 && (x-104)%100===0)target=32+Math.floor(random()*27);
    top+=Math.max(-3,Math.min(3,target-top));
    const end=Math.min(width-wall,x+10);
    const last=beds.at(-1);
    if(last?.top===top)last.end=end;
    else beds.push({x,end,base:wall,top});
  }
  const surface=x=>beds.find(b=>x>=b.x&&x<b.end).top;
  // Short grass shelves leave headroom over the through route.
  const ledges=[183,421,621].map(x=>{
    const base=Math.max(surface(x),surface(x+72))+48;
    return {x,end:x+72,base,top:base+10};
  });
  return {key,spawn:[56,surface(56)],beds:[...beds,...ledges]};
}
