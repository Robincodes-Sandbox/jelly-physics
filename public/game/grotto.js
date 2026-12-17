// Two rock silhouettes in the distance. Foreground silhouettes are
// reserved for real terrain and remain readable on low quality.
export function grotto(c,w,left,bottom,rise,detail){
  // Zooming out lowers the bottom of the view even on the summit.
  // Use its centre so the cavern ceiling cannot fade back over the sky.
  const depth=Math.min(1,Math.max(0,(300-bottom-rise*.5)/75));
  if(!depth)return;
  const middle=Math.min(1,Math.max(0,bottom/124));
  const mix=(a,b)=>'rgb('+a.map((v,i)=>Math.round(v+middle*(b[i]-v))).join(',')+')';
  c.save();
  c.globalAlpha=depth*.96;
  const tone=c.createLinearGradient(0,0,0,144);
  tone.addColorStop(0,'#111528');
  tone.addColorStop(.52,mix([52,59,89],[49,88,104]));
  tone.addColorStop(.82,mix([129,80,91],[72,122,118]));
  tone.addColorStop(1,'#1a2034');
  c.fillStyle=tone;c.fillRect(0,0,w,144);
  const scale=144/rise;
  for(const [speed,base,col] of [[.2,84,'#24344a'],[.42,112,'#1d233b']]){
    const start=Math.floor(left*speed);
    for(let x=0;x<w;x++){
      const u=start+x,phase=u/23+base;
      const bed=base+Math.floor(scale*(Math.sin(phase)*7+Math.cos(u/5)*2+Math.sin(u*17)*1.5));
      const tooth=Math.abs(Math.sin(u*.082+base))**18;
      const lower=bed-Math.floor(tooth*(16+14*Math.sin(phase)));
      const upper=22+Math.floor(18*Math.sin(phase)+9*Math.sin(u/6)+16*tooth);
      c.fillStyle=col;
      c.fillRect(x,lower,1,144-lower);
      c.fillRect(x,0,1,upper);
      if(detail&&tooth>.2){
        c.fillStyle='#697b8a40';
        c.fillRect(x,lower,1,4);
      }
    }
  }
  if(detail){
    for(let i=0;i<20;i++){
      const x=Math.round(i*31+7*Math.sin(i*4)-left*.57);
      if(x<-18||x>w+18)continue;
      const y=Math.round(62+Math.sin(i*6.9)*25+9*Math.cos(i*13));
      const glow=c.createRadialGradient(x,y,0,x,y,15);
      glow.addColorStop(0,'#7be6bc44');glow.addColorStop(1,'#7be6bc00');
      c.fillStyle=glow;c.fillRect(x-15,y-15,30,30);
      c.fillStyle='#9ce6c9';
      for(let j=0;j<5;j++)c.fillRect(x+Math.round(6*Math.cos(i+j*7)),y+Math.round(7*Math.sin(j*4)),1,1);
    }
  }
  c.restore();
}
