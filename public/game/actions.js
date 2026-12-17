import {trigger} from './fire.js';
import {blastRangePx,kickTicks,shakeTicks} from './feel.js';

export function actions(){
  const pull=trigger();
  let active,request,unlock=0,pending=0,shotUntil=-1;
  let frozen=0,shake=0,earlyJump=false,earlyShot;
  return {
    get slot(){return active},
    get frozen(){return frozen},
    get requested(){return pending<0?active:request},
    blocked(){shotUntil=-1},
    cancel(){earlyJump=false;earlyShot=null;shotUntil=-1;pending=0;request=active;pull(active,false,false)},
    begin(t,a,input,s){
      let {slot,fire,pressed,aim,jump}=input;
      if(frozen&&s.stop){
        frozen--;
        earlyJump||=jump;
        if(pressed)earlyShot=slot;
        return;
      }
      frozen=0;
      if(earlyShot===slot)pressed=fire=true;
      jump||=earlyJump;
      earlyShot=null;
      earlyJump=false;
      if(shake)shake--;
      if(slot!==request){
        request=slot;
        shotUntil=-1;
        pending=t+s.swap;
      }
      if(request!==active&&t>=unlock&&t<=pending)active=request;
      if(slot!==active&&t>pending)pending=-1;
      const held=pull(slot,fire,pressed);
      if(pressed&&slot===active&&s.fire&&[1,2,3,7].includes(slot))shotUntil=t+s.fire;
      if(!s.fire||a[8]||a[5]<=0)shotUntil=-1;
      const use=slot===active&&(held||t<=shotUntil);
      if(active===1&&s.level&&Math.abs(aim[0]-a[14])>10&&
        Math.abs(aim[1]-a[15])<=Math.abs(aim[0]-a[14])*Math.tan(s.level*Math.PI/180))aim=[aim[0],a[15]];
      return {slot:active,use,jump,aim};
    },
    fired(t){
      shotUntil=-1;
      if(active<4||active===7)unlock=t+kickTicks;
    },
    blast(a,x,y,s){
      if(Math.hypot(a[0]-x,a[1]+18-y)>blastRangePx)return;
      frozen=s.stop;
      shake=s.shake?shakeTicks:0;
    },
    offset(s){
      const d=s.shake*shake/shakeTicks;
      return [Math.cos(shake*2.7)*d,Math.sin(shake*2.7)*d];
    }
  };
}
