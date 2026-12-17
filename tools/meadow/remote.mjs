export async function record(){
  const {e,tick,pause}=await lab({key:487,beds:[{x:4,end:764,base:4,top:24}],spawn:[56,24]},{manualFocus:true});
  // Isolate the falling columns so boiling on contact cannot change the mass comparison.
  e.fill('rock',658,24,662,420);
  const {policy,ids}=e;
  const rows=[];
  for(let t=0;t<180;t++){
    while(!e.ready())await pause();
    const start=performance.now();
    if(t===150)policy.focus(512,0,256,144);
    const cost=performance.now()-start;
    if(!t){
      for(let i=0;i<96;i++){
        policy.pour(ids.water,620+i%12,372+Math.floor(i/12),0,-2);
        policy.pour(ids.lava,690+i%12,372+Math.floor(i/12),0,-2);
      }
    }
    tick();
    const copy=e.copy();
    let water=0,hot=0,yn=0,yh=0;
    for(let j=0;j<copy.length;j+=5){
      if(copy[j+4]===ids.water){water++;yn+=copy[j+1]}
      else {hot++;yh+=copy[j+1]}
    }
    const q=policy.snapshot().regions;
    rows.push([t,q[0],water,hot,+(yn/(water||1)).toFixed(2),+(yh/(hot||1)).toFixed(2),q[7],q[23],q[71],+cost.toFixed(4)]);
    await e.completed();
  }
  return {rows};
}
export function check({rows},assert){
  console.log(rows[10],rows[149],rows[150],rows.at(-1));
  assert(rows[10][8]===4&&rows[149][7]===4&&rows[150][7]===1);
  assert(rows.slice(10).every(a=>a[2]===96&&a[3]===96));
  for(const i of [4,5]){
    const arrival=rows.find(a=>a[2]&&a[i]<=30)[1];
    console.log('Arrival',i,arrival);
    assert(Math.abs(arrival-86)<=7);
  }
  for(const i of [4,5])assert(rows[10][i]>300&&rows[149][i]<32&&rows[99][i]<160);
}
