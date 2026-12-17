// Queue completion and delivering a mapped buffer to the client are distinct.
// Hold back the notification only. All physics and particles use real WebGPU.
export async function record(){
  const runs=[];
  const labels=['body forces readback','particles readback','stat readback','object environment readback'];
  for(const hot of [false,true])for(const delay of [0,12]){
    const {e}=await lab({key:487,spawn:[82,24],beds:[
      {x:4,end:764,base:4,top:24},{x:111,end:145,base:24,top:222}]});
    const rows=[],api=GPUBuffer.prototype,map=api.mapAsync;
    let held=0,pending=0;
    const counts=[0,0,0,0];
    api.mapAsync=function(...args){
      const ready=map.apply(this,args);
      const i=labels.indexOf(this.label);
      if(!delay||i<0||(!hot&&i!==0))return ready;
      held++;pending++;counts[i]++;
      return ready.then(()=>new Promise(resolve=>setTimeout(resolve,delay))).finally(()=>pending--);
    };
    try{
      for(let t=0;t<64;t++){
        for(let j=0;j<5;j++)e.policy.pour(e.ids.water,46,39+j,12,0);
        if(hot&&t<20)e.policy.pour(e.ids.lava,91,73,0,-2);
        const a=e.advance(1,{axis:0,jump:false,swim:false,duck:false,fire:false,aim:[215,73],slot:1},false);
        await e.completed();
        if(pending)throw Error('Unfinished maps at tick '+t);
        const [v,n,max]=e.limits();
        if(!(v<40&&n<max))throw Error('Unsafe force replay');
        rows.push([t,...a,e.read().particles]);
      }
      runs.push({delay,held,rows,hot,counts});
    }finally{api.mapAsync=map}
  }
  return runs;
}
export function check([base,slow,thermal,delayed],assert){
  const first=base.rows.findIndex((r,i)=>r.join()!==slow.rows[i].join());
  console.log('delayed',slow.held,'first mismatch',first,'final x',base.rows.at(-1)[1],slow.rows.at(-1)[1]);
  assert(slow.held>0&&base.rows.at(-1)[1]>84);
  assert.equal(first,-1);
  console.log('hot map counts',delayed.counts);
  assert(delayed.counts.every(n=>n>0));
  assert.deepEqual(thermal.rows,delayed.rows);
}
