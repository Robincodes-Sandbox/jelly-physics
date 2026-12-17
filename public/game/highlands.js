import {width,wall,randomStream} from './world.js';

// The ridge folds back at each end. Each ascent gains 144 pixels
// over three 48 px jumps. The upper trail is the ceiling below it.
export function highlands(key){
  const random=randomStream(key),beds=[],pits=[],arches=[];
  const ridges=[
    {from:wall,to:width-wall,centres:[154,350,533]},
    {from:wall,to:636,centres:[238,435]},
    {from:132,to:width-wall,centres:[322,532]}
  ];
  for(const [row,{from,to,centres}] of ridges.entries()){
    const level=144*row,phase=random()*6;
    const dips=centres.map(c=>{
      const x=c+Math.floor(random()*12)-6,half=25+Math.floor(random()*6);
      return {x,left:x-half,right:x+half,depth:27+Math.floor(random()*6),level};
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
      const top=level+(dip?49-dip.depth+Math.round(4*((x-dip.x)/28)**2):ground);
      const base=row===0?wall:level-Math.round(24+9*Math.sin(x/21)+5*Math.cos(x/10)+random()*4+10*Math.max(0,Math.sin(x/6))**8);
      beds.push({x,end:x+4,base,top,row});
    }
  }
  for(const [x,end,top] of [[716,764,92],[656,696,140],[4,52,236],[72,112,284]]){
    beds.push({x,end,base:top-8,top,step:true});
  }
  return {key,spawn:[56,52],beds,pits,arches,climb:true};
}
