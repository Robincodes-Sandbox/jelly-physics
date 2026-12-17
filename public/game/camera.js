import {width,height} from './world.js';

const clamp=(v,a,b)=>Math.max(a,Math.min(v,b));
const smooth=(value,goal,ms,tau)=>goal+(value-goal)*Math.exp(-ms/tau);

// All simulation and aiming coordinates stay in world pixels. The same
// transform carries the actor, lighting, particles and foreground art.
export function camera(stage,layer){
  let left=0,bottom=0,span=256,rise=144,scale=1,zoom=1;
  let centre,anchor,lead=0,vertical=0,stageW=256,stageH=144;
  const quiet=stage?matchMedia('(prefers-reduced-motion: reduce)'):{matches:false};
  function resize(){
    const r=stage.getBoundingClientRect();
    stageW=r.width;
    stageH=r.height;
  }
  if(stage){resize();new ResizeObserver(resize).observe(stage)}
  return {
    get left(){return left},
    get bottom(){return bottom},
    get span(){return span},
    get rise(){return rise},
    get zoom(){return zoom},
    follow(player,ms){
      const [x,y,vx,vy]=player;
      if(!Number.isFinite(x+y+vx+vy)||!stageH)return;
      const speed=Math.min(1,Math.abs(vx)/4.275);
      const falling=Math.max(0,Math.min(1,-vy/10));
      const wide=quiet.matches?0:Math.max(speed*.18,falling*.23);
      zoom=smooth(zoom,1-wide,ms,wide>1-zoom?165:320);
      if(wide===0&&1-zoom<.001)zoom=1;
      scale=stageH/144*zoom;
      span=stageW/scale;
      rise=stageH/scale;
      lead=smooth(lead,quiet.matches?0:Math.sign(vx)*speed*Math.min(34,span*.14),ms,155);
      centre=smooth(centre??x,x,ms,78);
      const body=y+18;
      anchor=clamp(anchor??body,body-18,body+14);
      vertical=smooth(vertical||body,anchor+Math.min(12,vy*1.6),ms,100);
      // Keep the full sprite in shot even after a long frame or a reversal.
      left=clamp(clamp(centre+lead,x-span*.24,x+span*.24)-span/2,0,width-span);
      bottom=clamp(clamp(vertical,body-rise*.24,body+rise*.24)-rise/2,0,height-rise);
      if(!layer)return;
      layer.style.width=width*scale+'px';
      layer.style.height=height*scale+'px';
      layer.style.transform='translate('+Math.round(-left*scale)+'px,'+
        Math.round(stageH-(height-bottom)*scale)+'px)';
    },
    aim([x,y]){
      const box=layer.getBoundingClientRect();
      const displacement=getComputedStyle(stage).translate.split(' ').map(parseFloat);
      x+=displacement[0]||0;
      y+=displacement[1]||0;
      return [(x-box.left)*width/box.width,(box.bottom-y)*height/box.height];
    }
  };
}
