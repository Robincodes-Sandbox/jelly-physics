// Frame-independent replay. Hash the observed particle words in stable order,
// the sprite, terrain changes, step count, substeps and region counters.
export async function browser(page,base){
  const runs=[];
  const cdp=await page.context().newCDPSession(page);
  for(const [high,hz,slow] of [[true,60],[false,60],[true,30],[false,144],[true,144],[false,30],[true,30,true]]){
    if(slow)await cdp.send('Emulation.setCPUThrottlingRate',{rate:4});
    const result=await page.evaluate(async({high,hz,slow})=>{
      const {e,survey}=await lab({key:487,spawn:[64,24],beds:[
        {x:4,end:764,base:4,top:24},{x:151,end:184,base:24,top:112}]});
      const rows=[];
      const hash=values=>{
        let sum=2166136261;
        for(const b of new Uint8Array(new Float64Array(values).buffer))sum=Math.imul(sum^b,16777619);
        return (sum>>>0).toString(16);
      };
      let shown=0;
      e.quality(high);
      for(let t=1;t<=125;t++){
        if(t===68)e.quality(!high);
        const slot=t<70?8:1;
        const a=e.advance(1,{axis:t>80?1:0,jump:t===84,swim:t>=84&&t<104,duck:false,
          slot,fire:t<65||t===77,pressed:t===1||t===77,aim:[160,47]},false);
        while(shown<Math.floor(t*hz/60)){e.draw(a,slot);shown++}
        if(slow){
          // Occupy the real queue with extra view passes and delay consumption.
          for(let j=0;j<3;j++)e.draw(a,slot);
          await new Promise(resolve=>setTimeout(resolve,19));
        }
        await e.completed();
        const [v,n,limit]=e.limits();
        if(!Number.isFinite(a[0]+v)||v>40||n>=limit)throw Error('Unsafe '+t);
        const copy=e.copy(),parts=[];
        for(let i=0;i<copy.length;i+=5)parts.push(parseInt(hash(copy.subarray(i,i+5)),16));
        const q=e.policy.snapshot();
        rows.push([t,hash([...a,...q.regions,q.used,q.reserved,n,v]),hash(parts.sort((a,b)=>a-b)),copy.length/5,e.kit.totals.chips]);
      }
      return {shown,rows,changed:survey().changed};
    },{high,hz,slow});
    runs.push({high,hz,slow:!!slow,...result});
  }
  return runs;
}
export function check(runs,assert){
  for(const r of runs){
    const first=r.rows.findIndex((a,i)=>a.join()!==runs[0].rows[i].join());
    console.log(r.high,r.hz,r.slow,r.shown,r.rows.at(-1),first);
    assert.equal(first,-1);
    assert.deepEqual(r.changed,runs[0].changed);
    assert(r.changed.length>0&&r.rows[65][3]>350);
  }
}
