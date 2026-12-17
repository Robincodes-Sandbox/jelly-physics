import {geology} from './geology.js';

export function anchor(world,engine) {
  const {spans,counts,marks}=world.climb?geology(world):{spans:[]};
  if(!world.climb)for(const {x,end,base,top} of world.beds){
    spans.push(['packed soil',x,base,end,top-4],['sod',x,top-4,end,top]);
  }
  for(const span of spans)engine.fill(...span);

  if(marks)engine.relief(marks);
  if(world.fault)engine.fault(world);

  // On-demand validation against the actual collision field. Never run on a frame.
  return function survey(){
    let intact=0,total=0;
    const changed=[];
    for(const [name,x0,y0,x1,y1] of spans){
      for(let y=y0;y<y1;y++)for(let x=x0;x<x1;x++){
        total++;
        if(engine.matches(name,x,y))intact++;
        else changed.push([x,y]);
      }
    }
    return {intact,total,changed,counts,rectangles:spans.length};
  };
}
