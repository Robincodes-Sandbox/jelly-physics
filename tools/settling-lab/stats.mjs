// ADR 0176. A single pile may have a pitted crown. The exterior faces
// stop on opposite sides of it. Keep the original peak split for comparison.
export function repose(h){
  const peak=Math.max(...h);
  if(peak<4)return {};
  function angle(lo,hi){
    let n=0,x=0,y=0,xx=0,xy=0;
    for(let i=lo;i<hi;i++){
      const p=h[i];
      if(p<.15*peak||p>.85*peak)continue;
      n++; x+=i; y+=p; xx+=i*i; xy+=p*i;
    }
    return n<3?NaN:Math.atan(Math.abs((n*xy-x*y)/(n*xx-x*x)))*180/Math.PI;
  }
  const centre=h.indexOf(peak),crown=v=>v>.85*peak;
  const left=angle(0,h.findIndex(crown)),right=angle(h.findLastIndex(crown)+1,h.length);
  const before=(angle(0,centre)+angle(centre,h.length))/2;
  const reading={};
  if(Number.isFinite(before))reading.anglePeakSplit=round(before);
  if(Number.isFinite(left+right)){
    reading.left=round(left);
    reading.right=round(right);
    reading.angle=round((left+right)/2);
  }
  return reading;
}
const round=x=>+x.toFixed(7);
export function measure(p,kg,{s,width,height,wall,key},prior){
  const resting=Array(width).fill(0),tops=Array(width).fill(0);
  const bins=new Map(),hist=new Uint16Array(width*height);
  const block=8;
  let total=0,kinetic=0,potential=0,xSum=0,ySum=0;
  for(let i=0;i<p.length;i+=5){
    const x=p[i],y=p[i+1],u=p[i+2],v=p[i+3],m=kg[p[i+4]];
    const col=Math.floor(x),row=Math.floor(y);
    if(!Number.isFinite(x+y+u+v+m))throw Error('Nonfinite particle');
    const sq=u*u+v*v;
    total+=m;
    kinetic+=.5*m*sq;
    potential+=m*9.81*s*(y-wall);
    xSum+=x*m; ySum+=y*m;
    if(row<0||row>=height||col<0||col>=width)throw Error('Outside sandbox');
    hist[row*width+col]++;
    tops[col]=Math.max(tops[col],y-wall+.5);
    if(sq<.05**2)resting[col]=Math.max(resting[col],y-wall+.5);
    const cell=Math.floor(col/block)+width*Math.floor(row/block);
    const bin=bins.get(cell)||[0,0,0,0,0];
    bin[0]+=x; bin[1]+=height-y; bin[2]+=u; bin[3]-=v; bin[4]++;
    bins.set(cell,bin);
  }
  const flow=[];
  for(const [,b] of [...bins].sort(([a],[c])=>a-c)){
    const [x,y,u,v,n]=b;
    if(u||v)flow.push([x/n,y/n,u/n/s,v/n/s].map(val=>+val.toFixed(4)));
  }
  const n=p.length/5;
  let changed=0;
  if(prior)for(let i=0;i<hist.length;i++)changed+=Math.abs(hist[i]-prior.hist[i]);
  const result={hist,flow,mass:round(total),kinetic:round(kinetic),potential:round(potential),
    rms:total?round(Math.sqrt(2*kinetic/total)):0,
    x:total?round(xSum/total):0,y:total?round(ySum/total):0,
    churn:n?round(changed/(2*n)):0};
  if(key==='sand'||key==='collapse'){
    Object.assign(result,repose(resting));
  }
  if(key==='water'||key==='lava'){
    // Four-pixel strips. Include vacant strips in the spread.
    const levels=[];
    const edge=key==='lava'?48:wall;
    for(let i=edge;i<width-edge;i+=4)levels.push(round(Math.max(...tops.slice(i,i+4))));
    result.levels=levels;
    result.spread=round(Math.max(...levels)-Math.min(...levels));
  }
  return result;
}

// A raw velocity can remain in a sleeping slot. Read bit 31 from the
// public JPS1 snapshot to use the same rest convention as take_motion.
// Refuse unfamiliar layouts or any disagreement with the parallel copy.
export function maskSleep(bytes,p,count){
  const d=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
  let at=0;
  const u32=()=>{const v=d.getUint32(at,true);at+=4;return v};
  const u16=()=>{const v=d.getUint16(at,true);at+=2;return v};
  if(u32()!==0x3153504a||u32()!==1)throw Error('Expected JPS1 v1');
  at+=20;
  for(let i=u16();i;i--){const length=u16();at+=length}
  const runs=u32();at+=13*runs;
  for(let i=u32();i;i--){
    at+=37;
    const mats=u32();at+=mats*2;
    const seeds=u32();at+=seeds;
  }
  const n=u32(),length=u32();
  if(n*5!==p.length||length!==n*48)throw Error('Unexpected Part layout');
  let slept=0;
  for(let j=0;j<n;j++,at+=48){
    const i=j*5,word=d.getUint32(at+32,true);
    if((word&65535)!==p[i+4]||d.getFloat32(at+8,true)!==p[i+2]||d.getFloat32(at+12,true)!==p[i+3])
      throw Error('Unmatched particle slots');
    if(word>>>31){
      p[i+2]=p[i+3]=0;
      slept++;
    }
  }
  if(slept!==count)throw Error('Sleep readbacks disagree');
}
