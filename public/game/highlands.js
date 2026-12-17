import {width,wall,randomStream} from './world.js';

// The ridge folds back at each end. Each ascent gains 144 pixels
// over three 48 px jumps. The upper trail is the ceiling below it.
export function highlands(key){
  const random=randomStream(key),beds=[],pits=[],arches=[];
  // Coarse critical path. Branches below the mine deck don't require a weapon for traversal.
  const route=[0,1,2,5,4,3,6,7,8];
  const ridges=[
    {from:wall,to:width-wall,centres:[154,350,533]},
    {from:wall,to:636,centres:[238,435]},
    {from:132,to:width-wall,centres:[322,532]}
  ];
  for(const [row,{from,to,centres}] of ridges.entries()){
    const level=144*row,phase=random()*6;
    const dips=centres.map((c,i)=>{
      const fixed=row===1&&i===1;
      const x=c+Math.floor(random()*18)-9,half=23+Math.floor(random()*10);
      // Seeded shallow washes alternate with full pits. Keep the mine and
      // the skylight over the upper cache in fixed vertical bands.
      const wash=(key>>>(i+row*3))%2===0&&!fixed&&!(row===2&&i===0);
      const depth=(wash?10:26)+Math.floor(random()*10);
      return fixed?{x:431,left:403,right:459,depth:28,level}:
        {x,left:x-half,right:x+half,depth,level};
    });
    pits.push(...dips);
    for(const p of dips)arches.push({x:p.x,half:90,level});
    let ground=row===0?52:44;
    for(let x=from;x<to;x+=4){
      const dip=dips.find(p=>x>=p.left&&x<p.right);
      const bank=dips.some(p=>x>=p.left-20&&x<p.right+20);
      const flat=(row===0&&x>580)||(row===1&&(x<176||x>508))||(row===2&&x<204);
      const target=flat?44:bank?49:row===0&&x<99?52:44+8*Math.sin(x/26+phase)+5*Math.cos(x/10);
      ground+=Math.max(-3,Math.min(3,Math.round(target-ground)));
      const edge=dip?Math.min(x-dip.left,dip.right-x):0;
      const lip=dip?Math.round((x<dip.x?5:3)*Math.max(0,1-edge/12)):0;
      const tunnel=dip&&(dip.depth<20||row===0&&dip===dips[1]);
      const top=level+(dip?49-(tunnel?Math.min(dip.depth,Math.min(16,Math.floor(edge*.5))):dip.depth-lip):ground);
      const base=row===0?wall:level-Math.round(24+9*Math.sin(x/21)+5*Math.cos(x/10)+random()*4+10*Math.max(0,Math.sin(x/6))**8);
      // Keep a standing corridor over the route, even where two ridges converge.
      const below=row?beds.find(b=>b.row===row-1&&b.x===x):null;
      beds.push({x,end:x+4,base:below?Math.max(base,below.top+48):base,top,row});
    }
  }
  for(const [x,end,top] of [[716,764,92],[656,696,140],[4,52,236],[72,112,284]]){
    beds.push({x,end,base:top-8,top,step:true});
  }
  return {key,route,branches:[{room:4,entrance:[430,166],secret:[338,126]},{room:7,entrance:[pits[5].x,337-pits[5].depth],secret:[437,260]}],spawn:[56,52],beds,pits,arches,climb:true};
}
