export async function record(){
  const {e,tick}=await lab({key:487,beds:[{x:4,end:764,base:4,top:24},{x:300,end:345,base:24,top:140}],spawn:[80,24]});
  const cases=[];
  for(const slot of [1,2,3,4,0,-1]){
    e.spawn([80,24]);
    const rows=[],shots=[];
    let last=0;
    for(let t=0;t<130;t++){
      const chosen=slot===0?(t<34?1:4):Math.abs(slot);
      const fire=slot<0?[2,3,26,50,74].includes(t):t>=2&&t<101;
      const a=tick({slot:chosen,fire,pressed:slot<0?fire:t===2,aim:[400,50]});
      if(a[12]>last)shots.push(t);
      const flash=e.flashes?.()??[];
      rows.push([t,chosen,+fire,+a[12].toFixed(3),+a[2].toFixed(2),+a[19].toFixed(3),...flash]);
      last=a[12];
      // Match the client feedback boundary before the next input.
      await e.completed();
    }
    cases.push({slot,rows,shots});
  }
  return cases;
}
export function check(cases,assert){
  console.log(cases.map(c=>[c.slot,c.shots]));
  for(const c of cases){
    const flashes=c.rows.filter(r=>r[6]>0);
    assert.equal(flashes.length,c.shots.length);
    assert(flashes.every(r=>r[2]&&r[5]>0));
    if(c.slot===4)assert(c.shots.length>6&&c.shots.at(-1)<101);
    else if(c.slot===-1)assert.deepEqual(c.shots,[2,26,50,74]);
    else assert.deepEqual(c.shots,[2]);
  }
}
