import {drawHeld,drawFlight} from '../viewer/carried.js';
import {height} from './world.js';

// Each completed tick contributes exactly one pose. Retain the final pair
// even when two or three fixed steps precede a single presentation.
export function painter(surface,v,kit,effects){
  const g=surface.getContext('2d'),art=new Map();
  let prev,last;
  function pose(a){
    if(!art.has(a[4])){
      const tile=Object.assign(document.createElement('canvas'),{width:26,height:36});
      tile.getContext('2d').putImageData(new ImageData(new Uint8ClampedArray(v.runner_art()),26),0,0);
      art.set(a[4],tile);
    }
    prev=last;
    last={a,shots:v.runner_objects_v1(),cover:v.runner_cover(),tick:v.ticks()};
    prev??=last;
  }
  function mix(a,b,t){return a+(b-a)*t}
  function angle(a,b,t){return a+t*Math.atan2(Math.sin(b-a),Math.cos(b-a))}
  function blend(t){
    const p=prev.a,a=Float32Array.from(last.a);
    for(const j of [0,1])a[j]=mix(p[j],a[j],t);
    if((a[4]>=6)===(p[4]>=6)&&p[11]===a[11]&&p[20]===a[20]){
      for(const j of [14,15,16,17,19])a[j]=mix(p[j],a[j],t);
      a[18]=angle(p[18],a[18],t);
    }else for(const j of [14,15,16,17])a[j]+=a[j%2]-last.a[j%2];
    const old=prev.shots,objects=last.shots.slice();
    for(let i=0;i<objects.length;i+=10){
      let known=false;
      for(let j=0;j<old.length;j+=10){
        if(old[j]!==objects[i]||old[j+1]!==objects[i+1])continue;
        known=true;
        for(const k of [2,3,7])objects[i+k]=mix(old[j+k],objects[i+k],t);
        objects[i+8]=angle(old[j+8],objects[i+8],t);
        break;
      }
      if(!known&&objects[i+7]<=1/60+1e-5){
        for(const k of [0,1])objects[i+2+k]=mix(last.a[16+k],objects[i+2+k],t);
        objects[i+7]*=t;
      }
    }
    return {drawn:a,objects,drawTick:mix(prev.tick,last.tick,t)};
  }
  function paint({drawn:a,objects,drawTick},view,slot){
    const {scale:s,x,y,stageW,stageH}=view;
    const w=Math.round(stageW),h=Math.round(stageH);
    if(surface.width!==w||surface.height!==h){surface.width=w;surface.height=h}
    g.resetTransform();g.clearRect(0,0,w,h);g.setTransform(s,0,0,s,x,y);
    g.imageSmoothingEnabled=false;
    if(a[5]>0){
      g.drawImage(art.get(a[4]),a[0]-13,height-a[1]-36);
      g.save();
      g.translate(a[14]-Math.round(a[14]),height-a[15]-Math.round(height-a[15]));
      drawHeld(g,a,1,[0,height]);
      g.restore();
      kit.draw(g,height,a,slot,drawTick);
      g.globalCompositeOperation='destination-out';
      for(let j=0;j<last.cover.length;j++){
        if(!last.cover[j])continue;
        g.globalAlpha=last.cover[j];
        g.fillRect(a[0]-48,height-a[1]+11-j,96,1);
      }
      g.globalAlpha=1;g.globalCompositeOperation='source-over';
    }
    drawFlight(g,v.runner_paths_v1(),objects,v.runner_wakes_v1(),1,[0,height]);
    effects.draw(g,drawTick,height);
  }
  return {pose,blend,paint};
}
