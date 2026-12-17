import {width,height} from './world.js';
import {defaults} from './feel.js';

const clamp=(x,a,b)=>Math.max(a,Math.min(b,x));
// Exact critically damped step for a fixed target. Duration in ms to
// reach ~60% of a step. Keep velocity across target changes.
function spring(tolerance=.001){
  let x,v=0;
  return (goal,dt,time)=>{
    if(x===undefined||!time){v=0;return x=goal}
    const w=2/time,d=x-goal,b=v+w*d,k=Math.exp(-w*dt);
    x=goal+(d+b*dt)*k;
    v=(v-w*b*dt)*k;
    if(Math.abs(x-goal)+Math.abs(v)*time<tolerance){x=goal;v=0}
    return x;
  };
}
function edge(x,max,r){
  if(!r)return clamp(x,0,max);
  const d=Math.min(x,max-x);
  const eased=d>=r?d:d<=-r?0:(d+r)**2/(4*r);
  return x<max/2?eased:max-eased;
}

export function camera(stage,layer,linear=false){
  let left=0,bottom=0,span=256,rise=144,zoom=1,stageW=256,stageH=144;
  let raw,previous,current,view,reduced;
  // Keep a minimum horizontal field on narrow screens, using the extra
  // vertical space to preview a drop instead of magnifying every step.
  function density(){
    // With no dynamic lens, reserve room for the full fall from the outset.
    const minSpan=reduced?288:clamp(220+100*(stageW/stageH-1),220,248);
    return Math.min(stageH/144,stageW/minSpan);
  }
  const snap=x=>Math.round(x*4096)/4096;
  let anchor,track,contact=0,falling=false,blast=0,land=0,rest=0,shift=[0,0];
  const floorLock=spring(),horizontal=spring(),vertical=spring(),lens=spring(linear?.001:.000001),lead=spring(),gaze=spring(),drop=spring();
  const quiet=stage?matchMedia('(prefers-reduced-motion: reduce)'):{matches:false};
  function resize(){
    const r=stage.getBoundingClientRect();
    stageW=r.width;stageH=r.height;
  }
  if(stage){resize();new ResizeObserver(resize).observe(stage)}
  return {
    get shift(){return shift},get raw(){return raw},get view(){return view},
    hold(){previous=current},
    present(alpha,a){
      if(!current||!stageW||!stageH)return;
      const mix=i=>previous[i]+(current[i]-previous[i])*alpha;
      const z=mix(2),s=density()*z;
      const w=stageW/s,h=stageH/s;
      const x=snap(-clamp(a[0]+mix(0)-w/2,0,width-w)*s);
      const y=snap(stageH-(height-clamp(a[1]+mix(1)-h/2,0,height-h))*s);
      layer.style.transform='matrix('+[s,0,0,s,x,y].join(',')+')';
      view={left:-x/s,bottom:height+(y-stageH)/s,span:w,rise:h,zoom:z,scale:s,x,y,stageW,stageH};
      return view;
    },
    get left(){return left},get bottom(){return bottom},
    get span(){return span},get rise(){return rise},get zoom(){return zoom},
    follow(a,ms,{settings:s=defaults,aim,points=[],open=0,blast:impact=false}={}){
      const [x,y,vx,vy]=a;
      if(!Number.isFinite(x+y+vx+vy)||!stageW||!stageH)return;
      reduced=quiet.matches||s.reduced;
      const body=y+18;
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
      const travel=linear?speed:speed*speed;
      const widen=Math.min(.29,Math.max(travel,down,land)*s.speedZoom+travel*open*s.openZoom+blast*s.blastZoom);
      blast*=Math.exp(-ms/290);
      if(blast<.001)blast=0;
      zoom=lens(reduced?1:1-widen,ms,reduced?0:s.zoomTime);
      const scale=density()*zoom;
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
      const ahead=lead(speed>.05?clamp(vx/4.275,-1,1)*s.look:rest,ms,linear?82:54);
      const aimOffset=gaze(aimX*s.aimLead*Math.min(1,span/256),ms,linear?105:115);
      const look=aim ? .55*ahead+.45*aimOffset : ahead;
      const band=s.windowPx*Math.max(.25,speed);
      track=clamp(track??x,x-band,x+band);
      const offset=reduced?0:clamp(look+pull,-span*.21,span*.21);
      const narrow=clamp(16/9-stageW/stageH,0,1);
      const focus=horizontal(track+offset,ms,s.springX*(1+narrow*.4));
      const floor=floorLock(falling||!s.platform?y:anchor,ms,falling?s.springY*.5:s.springY*2.1);
      const preview=drop(reduced?0:down*(s.lookDown+Math.min(s.lookDown,Math.max(0,anchor-y-95)*.12)),ms,100);
      raw=[track+offset,(falling||!s.platform?y:anchor)+34-preview,reduced?1:1-widen];
      const target=vertical(floor+34-preview,ms,s.springY*(1+narrow*2.1));
      const u=clamp(focus,x-span*.29,x+span*.29);
      const v=clamp(target,body-rise/2+25,body+rise/2-25);
      left=edge(u-span/2,width-span,s.edge);
      bottom=edge(v-rise/2,height-rise,s.edge*1.8);
      if(!layer)return;
      previous=current;
      current=[left+span/2-x,bottom+rise/2-y,zoom];
      previous??=current;
    },
    shake([dx,dy]){
      if(!stage)return;
      const s=reduced?0:stageH/144;
      shift=[dx*s,dy*s];
      stage.style.setProperty('--shake',shift[0]+'px '+shift[1]+'px');
    },
    aim([x,y],fixed=false){
      const box=stage.getBoundingClientRect();
      const r=(!fixed&&view)||{left,bottom,span,rise};
      return [r.left+(x-box.left)*r.span/box.width,r.bottom+(box.bottom-y)*r.rise/box.height];
    }
  };
}
