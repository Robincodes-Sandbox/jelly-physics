// 600 real seconds minimum. Wait for each GPU completion, never submit a backlog.
export async function record(){
  // Requested canvas size. scenes::sandbox clamps the interior to at
  // least 120 cells high, so this tank is 192 x 124 including the floor.
  const width=192,height=108;
  const {v,ids,tick,hash}=await start(width,height);
  v.paint(ids.water,4,4,188,11);
  v.paint(ids.gravel,75,35,89,43);
  const hz=Math.round(1/v.tick_s());
  const begin=performance.now(),minutes=10,rows=[],costs=[],windows=[];
  let due=begin,last=begin;
  console.log('Idle started at '+hz+' Hz');
  for(let t=1;t<=hz*minutes*60;t++){
    const elapsed=await tick();
    costs.push(elapsed);
    due+=1000/hz;
    if(due<performance.now()-100)due=performance.now();
    if(due>performance.now())await delay(due-performance.now());
    else if(t%4===0)await delay(2);
    if(t%hz===0){
      const now=performance.now();
      const line=await hash();
      rows.push([t,+(now-begin).toFixed(1),+(now-last).toFixed(1),...stats(costs.slice(-hz)),v.vmax(),v.substeps(),line]);
      last=now;
      if(t%(hz*60)===0){
        windows.push(stats(costs.slice(-hz*60)));
        console.log(JSON.stringify(rows.at(-1)));
      }
    }
  }
  const adapter=v.adapter();
  v.free();
  return {adapter,width,height,hz,minutes,windows,rows,costs:costs.map(x=>+x.toFixed(3))};
}
export function check({rows,hz},assert){
  console.log(rows[0],rows.at(-1));
  assert.equal(hz,60);
  assert.equal(rows.length,600);
  assert(rows.every((r,i)=>r[0]===(i+1)*hz&&r[0]===+r[9].split(' ')[0]));
  assert(rows.at(-1)[1]>=600000);
  assert(rows.every(r=>+r[9].split(' ')[1]===1400));
  const settled=rows.slice(59);
  assert.equal(new Set(settled.map(r=>r[9].split(' ')[2])).size,1);
  assert(settled.every(r=>r[7]<.001));
}
