import {camera as c} from './play-tuning.js';

const clamp=(value,lo,hi)=>Math.min(hi,Math.max(lo,value));
const reduced=matchMedia('(prefers-reduced-motion: reduce)');

// Translate the common parent once so light, player, water and pointer share a map.
// Tracking leaves the simulation dimensions and backing store alone.
export function followCamera(surface,width,height,d,[ox,oy]){
  const group=surface.parentElement, frame=group.parentElement;
  let active=false,last=-1,centre,anchor;
  function enable(on){
    active=on;
    last=-1;
    centre=anchor=null;
    frame?.classList.toggle('tracking',on);
    // The existing scene effects own transform.
    group.style.scale=on?String(c.zoom):'';
    group.style.translate='';
  }
  function draw(a,tick){
    if(!active||last===tick)return;
    const elapsed=last<0?1:Math.max(1,tick-last);
    last=tick;
    const x=a[0]-ox,y=oy-a[1]-c.bodyCentre*d;
    const lead=reduced.matches?0:(a[4]>=6?-1:1)*c.leadPx*d;
    const track=(i,value,quiet,size,offset)=>{
      const half=size/(2*c.zoom);
      anchor[i]=clamp(anchor[i],value-quiet*d,value+quiet*d);
      const target=clamp(anchor[i]+offset,half,size-half);
      const gap=target-centre[i];
      centre[i]+=Math.abs(gap)<c.stopGap*d?gap:gap*(1-(1-c.settle)**elapsed);
      centre[i]=clamp(centre[i],half,size-half);
      return clamp(50-100*c.zoom*centre[i]/size,100*(1-c.zoom),0);
    };
    if(!centre){
      anchor=[x,y];
      centre=[x+lead,y];
    }
    const left=track(0,x,c.quietX,width,lead);
    const top=track(1,y,c.quietY,height,0);
    group.style.translate=left+'% '+top+'%';
  }
  return {enable,draw,active:()=>active};
}
