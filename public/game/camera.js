import {width,height} from './world.js';
import {defaults} from './feel.js';

const clamp=(x,a,b)=>Math.max(a,Math.min(b,x));
// Exact critically damped step for a fixed target. Duration in ms to
// reach ~60% of a step. Keep velocity across target changes.
function spring(){
  let x,v=0;
  return (goal,dt,time)=>{
    if(x===undefined||!time){v=0;return x=goal}
    const w=2/time,d=x-goal,b=v+w*d,k=Math.exp(-w*dt);
    x=goal+(d+b*dt)*k;
    v=(v-w*b*dt)*k;
    if(Math.abs(x-goal)+Math.abs(v)*time<.001){x=goal;v=0}
    return x;
  };
}
function edge(x,max,r){
  if(!r)return clamp(x,0,max);
  const d=Math.min(x,max-x);
  const eased=d>=r?d:d<=-r?0:(d+r)**2/(4*r);
  return x<max/2?eased:max-eased;
}

export function camera(stage,layer){
  let left=0,bottom=0,span=256,rise=144,zoom=1,stageW=256,stageH=144;
  let raw;
  let anchor,track,contact=0,falling=false,blast=0,land=0,rest=0,shift=[0,0];
  const floorLock=spring(),horizontal=spring(),vertical=spring(),lens=spring(),lead=spring(),gaze=spring(),drop=spring();
  const quiet=stage?matchMedia('(prefers-reduced-motion: reduce)'):{matches:false};
  function resize(){
    const r=stage.getBoundingClientRect();
    stageW=r.width;stageH=r.height;
  }
  if(stage){resize();new ResizeObserver(resize).observe(stage)}
  return {
    get raw(){return raw},
    get left(){return left},get bottom(){return bottom},
    get span(){return span},get rise(){return rise},get zoom(){return zoom},
    follow(a,ms,{settings:s=defaults,aim,points=[],open=0,blast:impact=false}={}){
      const [x,y,vx,vy]=a;
      if(!Number.isFinite(x+y+vx+vy)||!stageW||!stageH)return;
      const reduced=quiet.matches,body=y+18;
      const speed=clamp(Math.abs(vx)/4.275,0,1);
      anchor??=y;
      contact=a[9]?contact+1:0;
      if(contact>=2){
        if(falling&&anchor-y>36)land=1;
        if(Math.abs(y-anchor)>3||falling)anchor=y;
        falling=false;
      }else if(!a[9]&&y<anchor-s.platform||a[10]>.25)falling=true;
      // A jump returning to its takeoff platform never enters falling follow.
      const down=falling?clamp(-vy/10,0,1):0;
      if(impact)blast=1;
      land=Math.max(0,land-ms/300);
      const widen=Math.min(.29,Math.max(speed,down,land)*s.speedZoom+speed*open*s.openZoom+blast*s.blastZoom);
      blast*=Math.exp(-ms/290);
      if(blast<.001)blast=0;
      zoom=lens(reduced?1:1-widen,ms,s.zoomTime);
      const scale=stageH/144*zoom;
      span=Math.min(width,stageW/scale);
      rise=stageH/scale;
      let pull=0;
      for(const [u,v] of points){
        const d=Math.hypot(u-x,v-body);
        const p=s.attract*clamp((100-d)/46,0,1)*clamp((u-x)/45,-1,1);
        if(Math.abs(p)>Math.abs(pull))pull=p;
      }
      const aimX=aim?clamp((aim[0]-x)/90,-1,1):0;
      if(speed>.5)rest=Math.sign(vx)*Math.min(9,s.look*.35);
      if(aimX*rest<0)rest=0;
      const look=lead(speed>.05?clamp(vx/4.275,-1,1)*s.look:rest,ms,82)+gaze(aimX*s.aimLead,ms,105);
      const band=s.windowPx*Math.max(.25,speed);
      track=clamp(track??x,x-band,x+band);
      const offset=reduced?0:clamp(look+pull,-span*.21,span*.21);
      const focus=horizontal(track+offset,ms,s.springX);
      const floor=floorLock(falling||!s.platform?y:anchor,ms,falling?s.springY*.5:s.springY*2.1);
      const preview=drop(reduced?0:down*(s.lookDown+Math.min(s.lookDown,Math.max(0,anchor-y-95)*.12)),ms,100);
      raw=[track+offset,(falling||!s.platform?y:anchor)+34-preview,reduced?1:1-widen];
      const target=vertical(floor+34-preview,ms,s.springY);
      const u=clamp(focus,x-span*.29,x+span*.29);
      const v=clamp(target,body-rise/2+25,body+rise/2-25);
      left=edge(u-span/2,width-span,s.edge);
      bottom=edge(v-rise/2,height-rise,s.edge*1.8);
      if(!layer)return;
      layer.style.width=width*scale+'px';
      layer.style.height=height*scale+'px';
      layer.style.transform='translate('+Math.round(-left*scale)+'px,'+Math.round(stageH-(height-bottom)*scale)+'px)';
    },
    shake([dx,dy]){
      if(!stage)return;
      const s=quiet.matches?0:stageH/144;
      shift=[dx*s,dy*s];
      stage.style.translate=shift[0]+'px '+shift[1]+'px';
    },
    aim([x,y]){
      const box=layer.getBoundingClientRect();
      return [(x+shift[0]-box.left)*width/box.width,(box.bottom-y-shift[1])*height/box.height];
    }
  };
}
