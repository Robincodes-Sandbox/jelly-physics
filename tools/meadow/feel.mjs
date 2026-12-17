export async function record(){
  const {defaults}=await import('./feel.js');
  const {e}=await lab({key:487,spawn:[208,24],beds:[
    {x:4,end:764,base:4,top:24},{x:6,end:128,base:24,top:105},
    {x:300,end:370,base:79,top:99},{x:520,end:594,base:24,top:84}]});
  const runs={};
  async function run(name,spawn,profile,n,input){
    e.spawn(spawn);
    e.tune({...defaults,...profile});
    const rows=runs[name]=[];
    for(let t=0;t<n;t++){
      const k={axis:0,swim:false,jump:false,slot:1,fire:false,duck:false,aim:[700,60],...input(t,rows)};
      const a=e.advance(1,k,false);
      await e.completed();
      rows.push([t,k.axis,+k.jump,+k.swim,...Array.from(a)]);
    }
    return rows;
  }
  for(const delay of [1,4,5,6,9,-1]){
    let edge;
    await run('edge'+delay,[115,105],delay<0?{grace:0}:{},31,(t,r)=>{
      if(r.length&&!r.at(-1)[13])edge??=t-1;
      return {axis:1,jump:t===edge+Math.abs(delay),swim:true};
    });
  }
  const jump=t=>({jump:t===2,swim:t>=2});
  const full=await run('full',[208,24],{},50,jump);
  const land=full.find(r=>r[0]>4&&r[13])[0];
  for(const lead of [8,9,-1])await run('early'+lead,[208,24],lead<0?{buffer:0}:{},48,
    t=>({...jump(t),jump:t===2||t===land-Math.abs(lead)}));
  for(const [key,value] of [['apex',0],['descent',1],['tap',0],['tap',28]])
    await run(key+value,[208,24],{[key]:value},46,t=>({...jump(t),swim:key!=='tap'||t<6}));
  for(const fall of [0,330])await run('fall'+fall,[669,226],{fall},54,()=>({}));
  for(const x of [288,290,292,294,296,298])for(const corner of [0,4])
    await run('corner'+x+'-'+corner,[x,24],{corner},20,jump);
  for(const x of [489,490,491,492,493,494])for(const reach of [0,3])
    await run('reach'+x+'-'+reach,[x,125],{reach},22,()=>({axis:1}));
  return runs;
}
export function check(r,assert){
  // tick, axis, press, hold, then the complete runner_state in binding order
  for(const rows of Object.values(r))assert(rows.every(row=>row.every(Number.isFinite)&&!row[12]));
  const near=(a,b)=>assert(Math.abs(a-b)<.002,a+' != '+b);
  const speed=rows=>Math.min(...rows.map(a=>a[7]));
  const top=rows=>Math.max(...rows.map(a=>a[5]));
  near(r.edge1[10][6]/.0375,114);
  for(const n of [1,4,5,6,9,-1]){
    const rows=r['edge'+n],at=rows.find(a=>a[2]);
    assert.equal(at[0]-rows.find(a=>!a[13])[0],Math.abs(n));
    assert.equal(at[7]>12,n>0&&n<=5);
  }
  const landing=r.full.find(a=>a[0]>4&&a[13])[0];
  for(const n of [8,9,-1]){
    const rows=r['early'+n];
    assert.equal(rows[landing-Math.abs(n)][2],1);
    assert.equal(rows[landing][7]>12,n===8);
  }
  assert.equal(landing,42);
  near(top(r.tap0),top(r.full));
  assert(top(r.tap28)-24>27&&top(r.tap28)-24<29);
  const hang=rows=>rows.filter((a,i)=>i&&Math.abs(rows[i-1][7]-a[7]-.159375)<.001).length;
  assert.equal(hang(r.full),2);
  assert.equal(hang(r.apex0),0);
  near((r.full[24][7]-r.full[25][7])/(r.descent1[24][7]-r.descent1[25][7]),1.25);
  near(speed(r.fall330)/.0375,-330);
  near(speed(r.fall0)/.0375,-360);
  near(r.fall330.at(-1)[9],52.4);
  near(r.fall0.at(-1)[9],52.4);
  for(const x of [288,290,292,294,296,298])for(const px of [0,4]){
    const rows=r['corner'+x+'-'+px];
    assert.equal(top(rows)>80,x<=290+px);
    assert(rows.every(a=>Math.abs(a[4]-x)<=px));
  }
  for(const x of [489,490,491,492,493,494])for(const px of [0,3]){
    const rows=r['reach'+x+'-'+px];
    assert.equal(!!rows[15][13]&&rows.at(-1)[5]>83,x+px>=494);
  }
  console.log(Object.keys(r).length,'traces, full arc',landing-2,'ticks');
}
