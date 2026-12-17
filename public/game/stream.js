import {landmarks} from './landmarks.js';
import {grotto} from './grotto.js';
import {randomStream} from './world.js';

const size=128,height=144;
function ridge(key,index){
  const canvas=document.createElement('canvas');
  canvas.width=size;
  canvas.height=height;
  const c=canvas.getContext('2d'),rand=randomStream(key+index*193);
  function box(x,y,w,h,colour){
    c.fillStyle=colour;
    c.fillRect(x,Math.floor(y),w,h);
  }
  for(const [base,amplitude,period,light,shade] of [
    [72,28,26,'#bf8990','#a07388'],[85,17,17,'#876985','#705e7e'],[97,10,22,'#475374','#3f4869']
  ]){
    for(let x=0;x<size;x++){
      const u=x+index*size;
      const a=u/period+base+.41*Math.sin(u/63+base);
      const y=base-amplitude*(Math.abs(Math.sin(a))+.15*Math.sin(4*a))-.9*Math.sin(u)-2*rand();
      box(x,y,1,height,Math.sin(a*2)<-.3?light:shade);
      if(y<50)box(x,y,1,2+rand()*4,'#f8c2aa');
    }
  }
  for(let i=0;i<45;i++){
    const x=Math.floor(rand()*size),top=81+rand()*25+6*Math.sin((index*size+x)/25);
    for(let k=0;k<4;k++){
      for(let j=0;j<7;j++){
        const r=(j*(k+2)/8)|0;
        box(x-r,top+k*4+j,1+r*2,1,'#303e57');
      }
    }
    box(x,top+17,1,height,'#303e57');
  }
  return canvas;
}

// Only keep the visible ridges and a guard chunk at each edge.
export function stream(sky,key,arches=[],solid=()=>true){
  const cache=new Map(),c=sky.getContext('2d');
  const range=document.createElement('canvas');
  range.height=height;
  let prev;
  return (left,span,bottom,rise,detail=true,tick=0)=>{
    const W=sky.clientWidth||256,H=sky.clientHeight||144;
    if(sky.width!==W||sky.height!==H){sky.width=W;sky.height=H}
    const k=H/144,w=W/k,origin=left+span/2-w/2,start=origin*.38;
    c.setTransform(k,0,0,k,0,0);
    const layers={sun:[(.68*w-origin*.07)*k,33*k],clouds:[-origin*.14*k,0],
      ridge:[-start*k,0],far:[-origin*.2*k,0],near:[-origin*.42*k,0],
      glow:[-origin*.57*k,0],arches:[-left*W/span,H+bottom*H/rise],beams:[-left*W/span,H+bottom*H/rise]};
    const skyTone=c.createLinearGradient(0,0,0,95);
    skyTone.addColorStop(0,'#475887');
    skyTone.addColorStop(.38,'#df8f90');
    skyTone.addColorStop(.8,'#ffc582');
    c.fillStyle=skyTone;
    c.fillRect(0,0,w,height);
    const sun=w*.68-origin*.07;
    // Rasterise the silhouette as one shape. Separate neighbouring rectangles
    // leave translucent scanlines whenever the logical scale is fractional.
    const disk=c.createLinearGradient(0,37,0,39);
    disk.addColorStop(0,'#fff1b3');disk.addColorStop(1,'#ffdb98');
    c.fillStyle=disk;c.beginPath();
    for(let y=-13;y<=13;y++){
      const r=Math.round(Math.sqrt(174-y*y));
      c.rect(sun-r,33+y,r*2,1);
    }
    c.fill();
    const random=randomStream(key);
    for(let i=0;i<45;i++){
      const x=Math.floor(random()*350)-origin*.14,y=Math.floor(9+random()*47);
      c.fillStyle=y<27?'#efacaa77':'#ffd19588';
      c.fillRect(x,y,Math.floor(2+random()*29),i%3===0?2:1);
    }
    const first=Math.floor(start/size)-1,end=Math.floor((start+w)/size)+1;
    if(prev!==first||range.width!==(end-first+1)*size){
      prev=first;
      range.width=(end-first+1)*size;
      const g=range.getContext('2d');
      for(const i of cache.keys())if(i<first||i>end)cache.delete(i);
      for(let i=first;i<=end;i++){
        if(!cache.has(i))cache.set(i,ridge(key,i));
        g.drawImage(cache.get(i),(i-first)*size,0);
      }
    }
    c.drawImage(range,first*size-start,0);
    if(arches.length)grotto(c,w,origin,bottom,rise,detail);
    c.setTransform(W/span,0,0,k,0,0);
    c.save();
    c.translate(0,144-(144-bottom)*144/rise);
    c.scale(1,144/rise);
    for(const arch of arches){
      if(arch.level===288)continue;
      c.save();
      c.translate(0,-(arch.level||0));
      const x=arch.x-left;
      if(x<-arch.half||x>span+arch.half){c.restore();continue}
      const shade=c.createLinearGradient(x-arch.half,0,x+arch.half,0);
      for(const [stop,colour] of [[0,'#15193100'],[.25,'#26243ace'],[.55,'#171730fc'],[.8,'#28243ec9'],[1,'#15193100']])shade.addColorStop(stop,colour);
      c.fillStyle=shade;
      // Fade the recess into open sky above the cavern mouth.
      for(let j=0;j<30;j++){
        c.globalAlpha=j/30;
        c.fillRect(x-arch.half,18+j,2*arch.half,1);
      }
      c.globalAlpha=1;
      c.fillRect(x-arch.half,48,2*arch.half,96);
      for(let i=-arch.half+5;i<arch.half-5;i+=3){
        const f=Math.cos(i/arch.half*1.56);
        c.fillStyle='rgba(38,40,62,'+f+')';
        const h=22+f*(16+10*Math.sin(i/6)+12*Math.cos(i/3));
        const lip=22+Math.round(12*(1-f)+6*Math.sin(i/11)+2*Math.sin(i/4));
        c.fillRect(x+i,lip,3,Math.round(h)+18-lip);
        c.fillStyle='rgba(19,20,38,'+f+')';
        c.fillRect(x+i,Math.round(144-h*1.4),3,88);
      }
      c.restore();
    }
    c.restore();
    if(arches.length)landmarks(c,span,left,bottom,rise,tick,solid);
    return layers;
  };
}
