export async function record(){
  const runs={};
  for(const scenario of ['wall','feet','jet','buried','heat']){
    const {e}=await lab({key:487,spawn:[82,24],beds:[
      {x:4,end:764,base:4,top:24},{x:111,end:145,base:24,top:222}]});
    const rows=runs[scenario]=[];
    if(scenario==='buried')e.fill('sand',50,64,108,160);
    for(let t=0;t<160;t++){
      const wall=scenario==='wall',rocket=scenario==='feet';
      if(scenario==='jet'&&t<95)for(let i=0;i<5;i++)e.policy.pour(e.ids.water,46,39+i,12,0);
      if(scenario==='heat'&&t<40)for(let i=0;i<6;i++)e.policy.pour(e.ids.lava,80+i,72,0,-3);
      const k={axis:wall?(t<96?1:-1):t>115?-1:0,swim:wall,jump:wall&&t%2===0,
        duck:false,slot:rocket?3:1,fire:rocket&&t===5,pressed:rocket&&t===5,aim:[82,0]};
      const a=e.advance(1,k,false);
      await e.completed();
      const [v,n,max]=e.limits();
      if(!(v<40&&n<max))throw Error('unstable '+scenario+' '+t);
      rows.push([t,k.axis,+k.jump,+k.fire,e.read().particles,...e.feedback(),...a]);
    }
  }
  return runs;
}
export function check(runs,assert){
  for(const [name,r] of Object.entries(runs)){
    console.log(name,...[10,11,15,18,20,4].map(i=>[Math.min(...r.map(a=>a[i])),Math.max(...r.map(a=>a[i]))]),r.at(-1)[10]);
    assert(r.every(a=>a.every(Number.isFinite)&&a[15]>=0&&a[15]<=100));
    if(name==='wall'){
      assert(r.every(a=>a[10]<102&&a[11]<85));
      assert(r.at(-1)[10]<20);
    }
    if(name==='feet')assert(r.every(a=>!a[22]&&!a[4])&&!r[5][30]);
    if(name==='jet')assert(r.some(a=>a[20]>.1&&a[10]>86)&&r.at(-1)[10]<20&&r.at(-1)[4]===475);
    if(name==='buried')assert(r.some(a=>a[18])&&r.at(-1)[15]<100&&r.every(a=>a[11]<25));
    if(name==='heat')assert(r.some(a=>a[16]>0)&&!r.at(-1)[15]);
  }
}
