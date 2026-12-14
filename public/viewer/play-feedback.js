import {feedback as style} from './play-tuning.js';

export function playFeedback(){
  let previous=new Float32Array(), tick=-1;
  const contacts=new Map();
  // A short hold at the damage position keeps a hit visible after the sprite
  // moves. Use simulation time so pausing also freezes the cue.
  function update(view,effects,frame,d,layer,stream){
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
          if(!stream||!contacts.has(id))changed=true;
          contacts.set(id,{x:bots[i+2],y:bots[i+3],until:now+style.contactTicks});
          break;
        }
      }
    }
    let defeated=false;
    for(let i=0;i<previous.length;i+=8){
      const id=previous[i];
      let present=false;
      for(let j=0;j<bots.length;j+=8)if(bots[j]===id){present=true;break;}
      // A lethal first hit has no surviving row to flash. Exclude robots leaving the room.
      const x=previous[i+2],y=previous[i+3];
      if(!present && x>=0 && x<layer.width && y>=0 && y<layer.height){
        effects.defeat(x,y+style.contactRise*d,tick);
        contacts.set(id,{x,y,until:tick+style.contactTicks});
        defeated=true;
      }
    }
    if(changed||defeated)effects.hit(frame,defeated);
    previous=bots;
    return changed||defeated;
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
