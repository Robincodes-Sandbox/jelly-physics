import {width,height,screenWidth} from './world.js';

export function camera(stage,layer){
  let left=0,span=screenWidth,scale=1,lead=0;
  function resize(){
    scale=stage.clientHeight/height;
    span=stage.clientWidth/scale;
    layer.style.width=width*scale+'px';
  }
  resize();
  new ResizeObserver(resize).observe(stage);
  return {
    get left(){return left},
    get span(){return span},
    follow(player,ms){
      const x=player[0],vx=player[2];
      if(!Number.isFinite(x))return;
      const ease=1-Math.exp(-ms/115);
      lead+=(Math.sign(vx)*Math.min(26,span*.12)-lead)*ease;
      const goal=x-span/2+lead;
      left=Math.max(0,Math.min(width-span,left+(goal-left)*ease));
      layer.style.transform='translateX('+Math.round(-left*scale)+'px)';
    },
    aim([x,y]){
      const box=layer.getBoundingClientRect();
      return [(x-box.left)*width/box.width,(box.bottom-y)*height/box.height];
    }
  };
}
