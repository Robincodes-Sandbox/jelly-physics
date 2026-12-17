// A distributed intake along the bottom. Maintain circuit stock, not the
// height of the surface. The block never enters the feedback signal.
export function lavaSpring(port,lava,{x,y,wide=80,deep=20,rate=18,crust}){
  const target=wide*deep;
  let trim=0,slot=0;
  port(0,lava,x+14,y+deep+24,rate);
  return (copy)=>{
    let count=0;
    const wet=[];
    for(let i=0;i<copy.length;i+=5){
      const px=copy[i],py=copy[i+1],m=copy[i+4];
      if((m!==lava&&m!==crust)||px<x-6||px>=x+wide+80||py<y-2||py>=y+deep+50)continue;
      count++;
      if(px>=x+2&&px<x+wide-2&&py<y+8)wet.push(i);
    }
    // No stored credit for an empty intake. Rotate to avoid draining
    // the same dry pixel while a viscous liquid creeps back towards it.
    const error=count-target;
    trim=Math.max(-rate*.85,Math.min(rate,trim+error*.001));
    const drain=Math.max(0,Math.min(rate*2.5,rate+trim+error*.42));
    port(0,lava,x+14,y+deep+24,error>wide*.7?0:rate);
    if(wet.length){
      const i=wet[(slot+=37)%wet.length];
      port(1,copy[i+4],Math.floor(copy[i]),Math.floor(copy[i+1]),-drain);
    }else port(1,lava,x+1,y+1,0);
    return [count,drain];
  };
}
