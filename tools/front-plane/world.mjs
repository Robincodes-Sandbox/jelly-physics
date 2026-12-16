// Read the actual JPS1 data at the end of a tick. Do not use the lagging HUD tally.
export function unpack(buf, c) {
  const b=new DataView(buf.buffer,buf.byteOffset,buf.length);
  const u=i=>b.getUint32(i,true),h=i=>b.getUint16(i,true),f=i=>b.getFloat32(i,true);
  if (u(0)!==0x3153504a||u(4)!==1) throw Error('unsupported setup schema');
  const pixel=f(16), play=f(20);
  const slots=h(28),ground={},bodies={},count={},held={},debited={},solutes={},poses=[];
  let p=30;
  for(let i=0;i<slots;i++)p+=2+h(p);
  const runs=u(p);p+=4;
  const flags=p+12;
  for(let i=0;i<runs;i++,p+=13){
    const id=h(p+10);
    ground[id]=(ground[id]||0)+h(p+8);
  }
  const nb=u(p);p+=4;
  const body=p;
  for(let i=0;i<nb;i++){
    poses.push([f(p)/play,f(p+4)/play]);
    const length=u(p+37);p+=41;
    for(let j=0;j<length;j++,p+=2)if(h(p))bodies[h(p)]=(bodies[h(p)]||0)+1;
    p+=4+u(p);
  }
  const np=u(p),raw=p+8,state=raw+u(p+4)+4;
  if (u(p+4)!==48*np||u(state-4)!==16*np)throw Error('JPS1 stride changed');
  let inside=0,past=0,speed=0,flow=0,hot=0;
  const side=c.side||1;
  const radius=c.kind==='through'?(c.shape==='chamber'?25:10):11;
  for(let i=0;i<np;i++){
    const q=raw+48*i, w=state+16*i;
    const id=h(q+32),x=f(q)/play,y=f(q+4)/play,vx=f(q+8),vy=f(q+12);
    if(!(id>0&&id<slots&&Number.isFinite(x+y+vx+vy)))throw Error('invalid particle '+i);
    count[id]=(count[id]||0)+1;
    const wet=u(w+4);
    // Pore grains pack a slot into the top byte. Boiling liquids
    // use all 32 bits of the same word, including at the LOW scale.
    if(wet){
      if(!(wet>>>24)||id===2||id===29)debited[id]=(debited[id]||0)+wet;
      else held[wet>>>24]=(held[wet>>>24]||0)+(wet&0xffffff);
    }
    if(u(w+8))solutes[id]=(solutes[id]||0)+u(w+8);
    if(f(w)>0)hot++;
    speed=Math.max(speed,vx*vx+vy*vy);
    if(Math.abs(x-96)<radius){inside++;flow+=vx*side}
    if((x-96)*side>=radius)past++;
  }
  return {b,raw,np,runs,flags,body,pixel,play,row:{count,held,debited,solutes,ground,bodies,poses,inside,past,hot,
    flow:+flow.toFixed(3),speed:+Math.sqrt(speed).toFixed(4)}};
}

export async function setup(v,queue){
  for(let i=0;i<60;i++){
    v.request_setup_snapshot();
    await queue.onSubmittedWorkDone();
    const bytes=v.take_setup_snapshot();
    if(bytes)return bytes;
    await new Promise(resolve=>setTimeout(resolve,0));
  }
  throw Error('setup read timed out');
}

export function loadPulse(v,bytes,c){
  const {b,raw,np}=unpack(bytes,c);
  for(let i=0;i<np;i++)b.setFloat32(raw+i*48+8,c.side*3.2,true);
  v.load_setup_snapshot(bytes);
}

export function moveBody(v,bytes,c){
  const {b,body,play}=unpack(bytes,c);
  if(c.op==='drag')b.setFloat32(body,b.getFloat32(body,true)+3*play,true);
  else b.setFloat32(body+20,3,true);
  v.load_setup_snapshot(bytes);
}

export function legacy(v,bytes,c){
  const {flags,runs}=unpack(bytes,c);
  for(let i=0;i<runs;i++)bytes[flags+13*i]&=~16;
  v.load_setup_snapshot(bytes);
}
