import {feedback as style} from './play-tuning.js';

export function playFeedback(){
  let previous=new Float32Array(), tick=-1;
  const contacts=new Map();
  // A short hold at the damage position keeps a hit visible after the sprite
  // moves. Use simulation time so pausing also freezes the cue.
  function update(view){
    const now=view.ticks();
    if(now===tick)return false;
    if(now<tick){contacts.clear();previous=new Float32Array();}
    tick=now;
    for(const [id,c] of contacts)if(now>=c.until)contacts.delete(id);
    const bots=view.robot_state();
    let changed=false;
    for(let i=0;i<bots.length;i+=8){
      const id=bots[i];
      if(!bots[i+7])continue;
      for(let j=0;j<previous.length;j+=8){
        if(previous[j]===id && previous[j+6]>bots[i+6]){
          contacts.set(id,{x:bots[i+2],y:bots[i+3],until:now+style.contactTicks});
          changed=true;
          break;
        }
      }
    }
    previous=bots;
    return changed;
  }
  function paint(ctx,d,[ox,oy],aim,held){
    function marker(x,y,gap,ink,hit){
      const u=Math.round(x-ox),v=Math.round(oy-y);
      for(const pad of [1,0]){
        ctx.fillStyle=pad?style.outline:ink;
        for(const sign of [-1,1]){
          const offset=sign*gap-(sign<0?style.stroke-1:0);
          const arm=(x,y,w,h)=>ctx.fillRect(u+(x-pad)*d,v+(y-pad)*d,(w+2*pad)*d,(h+2*pad)*d);
          if(hit){
            for(const side of [-1,1]){
              arm(offset,side*gap,style.stroke,1);
              arm(sign*(gap+style.stroke-1),side*gap-(side>0?style.stroke-1:0),1,style.stroke);
            }
          }else{
            arm(offset,0,style.stroke,1);
            arm(0,offset,1,style.stroke);
          }
        }
      }
    }
    if(aim)marker(...aim,held?style.activeGap:style.idleGap,held?style.active:style.idle,false);
    for(const c of contacts.values())marker(c.x,c.y+style.contactRise*d,style.contactGap,style.hit,true);
  }
  return {update,paint};
}
