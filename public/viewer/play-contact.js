import {response as fx} from './play-tuning.js';

const reduced=matchMedia('(prefers-reduced-motion: reduce)');
let audio;
export function enableAudio(){
  if(!window.AudioContext)return;
  audio??=new AudioContext();
  if(audio.state==='suspended')audio.resume().catch(()=>{});
}
function chime(frequency){
  if(audio?.state!=='running')return;
  const tone=audio.createOscillator(),level=audio.createGain(),t=audio.currentTime;
  tone.frequency.value=frequency;
  tone.type='triangle';
  level.gain.setValueAtTime(fx.volume,t);
  level.gain.exponentialRampToValueAtTime(.0001,t+fx.soundSeconds);
  tone.connect(level).connect(audio.destination);
  tone.start(t);tone.stop(t+fx.soundSeconds);
}

export function contactEffects(){
  const bursts=[];
  let landing,falling=false;
  let last=-Infinity,until=-Infinity,frame,priorKick=0,spraying=false;
  function action(a,held){
    const stream=a[11]===5&&held&&a[20];
    if(a[19]>priorKick || (stream&&!spraying))chime(fx.actionHz);
    priorKick=a[19];spraying=stream;
  }
  function clear(){
    if(frame)frame.style.removeProperty('--impact');
    priorKick=0;spraying=false;
    frame=null;last=until=-Infinity;bursts.length=0;
    landing=null;falling=false;
  }
  function hit(group,defeat){
    const now=performance.now();
    if(defeat||now-last>=fx.repeatMs)chime(defeat?fx.defeatHz:fx.soundHz);
    if(now-last<fx.repeatMs)return;
    last=now;until=now+fx.stopMs;
    frame=group;
  }
  function holding(){
    const now=performance.now();
    if(frame){
      const remaining=Math.max(0,(until-now)/fx.stopMs);
      const shift=reduced.matches?0:Math.round(fx.offsetPx*remaining*(remaining>.5?1:-1));
      if(remaining)frame.style.setProperty('--impact',shift+'px');
      else {frame.style.removeProperty('--impact');frame=null;}
    }
    return now<until;
  }
  function defeat(x,y,tick){
    bursts.push({x,y,tick});
  }
  function paint(ctx,d,[ox,oy],a,tick){
    if(falling&&a[9]&&a[10]<.2){
      landing={x:a[0],y:a[1],tick};
      chime(fx.landingHz);
    }
    falling=!a[9]&&a[3]<-fx.landingSpeed;
    if(landing&&tick-landing.tick<fx.landingTicks){
      const t=reduced.matches ? .25 : (tick-landing.tick)/fx.landingTicks;
      ctx.fillStyle='#cfba93';
      for(const side of [-1,1])for(let p=0;p<3;p++){
        const u=side*(5+p*2+fx.landingWidth*t);
        const v=1+4*t*(1-t)*(p+1);
        ctx.fillRect(Math.round(landing.x-ox+u*d),Math.round(oy-landing.y-v*d),d*(t<.5?2:1),d);
      }
    }
    if(a[23]>0 && Math.floor(tick/fx.blinkTicks)%2===0){
      const x=Math.round(a[0]-ox),y=Math.round(oy-a[1]);
      ctx.fillStyle='#ff6171';
      for(const side of [-1,1]){
        ctx.fillRect(x+side*12*d,y-27*d,d,18*d);
        ctx.fillRect(x+side*10*d,y-30*d,2*d,2*d);
      }
    }
    while(bursts.length&&tick-bursts[0].tick>=fx.burstTicks)bursts.shift();
    for(const b of bursts){
      const t=(tick-b.tick)/fx.burstTicks;
      const r=fx.burstRadius*d*(reduced.matches ? .4 : Math.sqrt(t));
      for(let i=0;i<fx.burstCount;i++){
        const theta=2*Math.PI*i/fx.burstCount;
        ctx.fillStyle=i%2?'#ffda6d':'#ff8247';
        const size=t<.45?2*d:d;
        ctx.fillRect(Math.round(b.x-ox+Math.cos(theta)*r),Math.round(oy-b.y+Math.sin(theta)*r),size,size);
      }
    }
  }
  return {clear,hit,holding,defeat,paint,action};
}
