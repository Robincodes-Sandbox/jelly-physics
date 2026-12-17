import {width,height,screenWidth} from './world.js';

export const capacity=65536;
const cellH=144,cols=width/screenWidth,rooms=cols*Math.ceil(height/cellH);
const stock=18000,streamLimit=8200,guard=32;
const local={1:5200,2:2600,4:1100};
const region=(x,y)=>Math.floor(x/screenWidth)+cols*Math.floor(y/cellH);
const delayTicks=24,fragmentReserve=2048;

export function budget(api){
  if(!api.init(screenWidth,cellH,stock))throw Error('Region grid unavailable');
  let tick=0,used=0,reserved=0,rejected=0,limited=0,changes=0;
  const regions=Array.from({length:rooms},()=>({stride:0,until:0,count:0}));
  const flights=[],pending=[];
  function focus(x,y,w,h){
    regions.forEach((r,i)=>{
      const u=i%cols*screenWidth,v=Math.floor(i/cols)*cellH;
      const dx=Math.max(0,u-x-w,x-u-screenWidth),dy=Math.max(0,v-y-h,y-v-cellH);
      const stride=dx<=guard&&dy<=guard?1:dx<=screenWidth*.6&&dy<=cellH*.6?2:4;
      if(r.stride&&stride>r.stride&&tick<r.until)return;
      if(stride<=r.stride)r.until=tick+delayTicks;
      if(stride===r.stride)return;
      r.stride=stride;
      r.until=tick+delayTicks;
      api.activity(i,stride,local[stride]+fragmentReserve);
      changes++;
    });
  }
  focus(0,0,screenWidth,cellH);
  function begin(){
    tick++;
    const read=api.read();
    used=0;
    regions.forEach((r,i)=>{
      r.count=read[i*8+1]+read[i*8+3];
      used+=r.count;
    });
    while(flights.length&&flights[0].expires<=tick)reserved-=flights.shift().count;
    // Pending fragments keep their reservation, including during a camera change.
    for(let k=Math.min(32,pending.length);k>0;k--){
      const part=pending.shift();
      if(transfer(part))reserved--;
      else pending.push(part);
    }
  }
  function transfer([m,x,y,vx,vy]){
    const r=regions[region(x,y)];
    if(!r||!api.emit(m,x,y,vx,vy))return false;
    used++;r.count++;
    return true;
  }
  function deny(){rejected++;limited=tick+24;return false}
  function pour(m,x,y,vx,vy){
    const r=regions[region(x,y)];
    if(!r||r.count>=local[r.stride]||used>=streamLimit||used+reserved>=stock)return deny();
    return transfer([m,x,y,vx,vy]);
  }
  function release(x,y,...args){
    if(used+reserved>=stock)return deny();
    if(!api.release(x,y,...args))return false;
    used++;
    regions[region(x,y)].count++;
    return true;
  }
  function event(count,duration){
    if(used+reserved+count>stock)return deny();
    reserved+=count;
    // Retire in expiry order, even for a short-lived hit after a grenade.
    flights.push({count,expires:tick+duration});
    flights.sort((a,b)=>a.expires-b.expires);
    return true;
  }
  function body(parts){
    if(used+reserved+parts.length>stock||parts.length>fragmentReserve)return null;
    const owned=parts.slice();
    reserved+=owned.length;
    return {
      get remaining(){return owned.length},
      breakOff(n=owned.length){
        for(const part of owned.splice(0,n)){
          if(transfer(part))reserved--;
          else pending.push(part);
        }
      }
    };
  }
  return {begin,focus,pour,release,event,body,get limited(){return tick<limited},
    snapshot:()=>({tick,used,reserved,pending:pending.length,rejected,changes,regions:Array.from(api.read())})};
}
