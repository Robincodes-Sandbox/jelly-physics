// One press owns one slot through release. Switching equipment while
// firing must never turn a pistol shot into an automatic burst.
export function trigger(){
  let held=false,owner=0;
  return (slot,down,edge)=>{
    const fresh=down&&(edge||!held);
    if(fresh)owner=slot;
    if(!down||slot!==owner)owner=0;
    held=down;
    return owner===slot&&(fresh||slot>=4&&slot!==7);
  };
}

export function reportSound(){
  let context;
  return {
    unlock(){
      if(!window.AudioContext)return;
      context??=new AudioContext();
      if(context.state==='suspended')context.resume().catch(()=>{});
    },
    shot(slot){
      if(context?.state!=='running')return;
      const t=context.currentTime,length=[0,.09,.19,.24,.065,.09,.14,.21,.11][slot];
      const filter=context.createBiquadFilter(),amp=context.createGain();
      filter.frequency.setValueAtTime([0,2800,1800,750,3200,2200,540,2200,5000][slot],t);
      filter.frequency.exponentialRampToValueAtTime(120,t+length);
      const sound=context.createBufferSource();
      sound.buffer=context.createBuffer(1,Math.ceil(context.sampleRate*length),context.sampleRate);
      const samples=sound.buffer.getChannelData(0);
      for(let i=0;i<samples.length;i++)samples[i]=Math.random()*2-1;
      amp.gain.setValueAtTime(slot===6||slot===8?.055:.22,t);
      amp.gain.exponentialRampToValueAtTime(.001,t+length);
      sound.connect(filter).connect(amp).connect(context.destination);
      sound.start(t);
    }
  };
}

// Events are emitted by the shared projectile simulation, including ricochets.
export function feedback(){
  let sparks=[];
  return {
    add(tick,events){
      const flashes=[];
      for(let i=0;i<events.length;i+=6){
        const [code,x,y,angle,slot,count]=events.subarray(i,i+6);
        if(code===7){
          flashes.push(slot,count);
          sparks.push({tick,x,y,angle,flash:true});
        }else if((code===1||code===2)&&sparks.length<80){
          sparks.push({tick,x,y,angle:0,flash:false});
        }
      }
      return flashes;
    },
    draw(g,now,h){
      sparks=sparks.filter(s=>now-s.tick<(s.flash?3:7));
      for(const s of sparks){
        const age=now-s.tick;
        for(let i=-2;i<=2;i++){
          const r=s.flash?9-age*2-Math.abs(i)*2:1+age;
          const a=s.angle+i*(s.flash?.32:1.26);
          g.fillStyle=s.flash&&i===0?'#fff7ce':s.flash?'#ffae42':'#ffe692';
          for(let j=s.flash?0:r;j<=r;j++){
            g.fillRect(Math.round(s.x+j*Math.cos(a)),Math.round(h-s.y-j*Math.sin(a)),2,1);
          }
        }
      }
    }
  };
}
