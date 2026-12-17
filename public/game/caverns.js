import {width,wall,randomStream} from './world.js';

// Columns carry real collision material. Protect a flat landing on either
// side of each pit and limit the other changes in height to a walkable step.
export function caverns(key){
  const roll=randomStream(key),beds=[],pits=[],arches=[];
  for(const centre of [154,382,631]){
    const x=centre+Math.floor(roll()*15)-7;
    const half=26+Math.floor(roll()*6);
    pits.push({x,left:x-half,right:x+half,depth:30+Math.floor(roll()*6)});
    arches.push({x:x+24,half:77+Math.floor(roll()*16)});
  }
  let surface=52;
  const phase=roll()*6;
  for(let x=wall;x<width-wall;x+=4){
    const end=x+4;
    const pit=pits.find(p=>x>=p.left&&x<p.right);
    const bank=pits.some(p=>x>=p.left-20&&x<p.right+20);
    const target=x<98?52:bank?49:44+9*Math.sin(x/28+phase)+4*Math.sin(x/10);
    surface+=Math.max(-3,Math.min(3,Math.round(target)-surface));
    const top=pit?49-pit.depth+Math.round(5*((x-pit.x)/28)**2):surface;
    beds.push({x,end,base:wall,top});
    for(const arch of arches){
      const t=(x-arch.x)/arch.half;
      if(Math.abs(t)>=1)continue;
      const dome=Math.sqrt(1-t*t);
      const base=Math.round(109+10*dome+5*Math.sin(x/14)+roll()*4-14*Math.max(0,Math.cos(x/6))**8);
      beds.push({x,end,base,top:126+Math.round(10*dome+2*Math.sin(x/11)),roof:true});
    }
  }
  return {key,spawn:[56,52],beds,pits,arches};
}
