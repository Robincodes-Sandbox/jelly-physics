export async function record(){
  const runs=[];
  for(const hz of [60,60,30,144]){
    const {e}=await lab({key:487,spawn:[82,24],beds:[
      {x:4,end:764,base:4,top:24},{x:111,end:145,base:24,top:222}]});
    e.quality(hz===60);
    e.fill('sand',50,64,108,160);
    let shown=0;
    const rows=[];
    for(let t=0;t<160;t++){
      const a=e.advance(1,{axis:t>115?-1:0,swim:false,jump:false,duck:false,slot:1,fire:false,aim:[82,0]},false);
      while(shown<Math.floor((t+1)*hz/60)){e.draw(a,1);shown++}
      await e.completed();
      const p=e.copy(),bits=new Uint32Array(p.buffer,p.byteOffset,p.length);
      let total=0;
      for(let j=0;j<bits.length;j+=5){
        let h=2166136261;
        for(let m=0;m<5;m++)h=Math.imul(h^bits[j+m],16777619);
        total=(total+h)>>>0;
      }
      rows.push([t,total,p.length/5,...a]);
    }
    runs.push({hz,shown,rows});
  }
  return runs;
}
export function check(runs,assert){
  for(const r of runs){
    const first=r.rows.findIndex((row,t)=>row.join()!==runs[0].rows[t].join());
    console.log(r.hz,first,r.rows.at(-1).slice(0,6));
    assert.equal(first,-1);
    assert.equal(r.rows.at(-1)[2],5568);
    assert(r.rows.some(row=>row[11]));
  }
}
