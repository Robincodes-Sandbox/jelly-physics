export async function record(){
  const {defaults}=await import('./feel.js');
  const runs={};
  const {e}=await lab({key:487,spawn:[56,24],beds:[{x:4,end:764,base:4,top:24}]});
  async function run(name,profile,n,input){
    e.spawn([100,24]);e.tune({...defaults,...profile});
    const rows=runs[name]=[];
    for(let t=0;t<n;t++){
      const k={axis:0,jump:false,swim:false,duck:false,slot:1,fire:false,aim:[203,41],...input(t,rows)};
      const a=e.advance(1,k,false);
      await e.completed();
      rows.push([t,k.slot,+k.fire,+!!k.pressed,+!!e.flashes().length,...e.feedback(),...a]);
    }
    return rows;
  }
  const press=t=>({fire:t===3,pressed:t===3});
  const base=await run('pistol',{},36,press);
  const ready=base.find(r=>r[0]>3&&!r[22])[0]+1;
  for(const lead of [4,5,-1])await run('shot'+lead,lead<0?{fire:0}:{},36,
    t=>press(t===ready-Math.abs(lead)?3:t));
  for(const window of [0,2,3,4])await run('swap'+window,{swap:window},12,
    t=>({...press(t),slot:t<4?1:2}));
  for(const angle of [0,1,2])await run('aim'+angle,{level:angle?1.5:0},8,
    t=>({aim:[203,41+100*Math.tan((angle||1)*Math.PI/180)]}));
  await run('mash',{},88,t=>({slot:1+t%2,fire:true,pressed:true}));
  await run('rifle',{},64,t=>({slot:4,fire:true,pressed:t===0}));
  for(const on of [false,true])await run('blast'+on,on?{}:{stop:0,shake:0},115,
    (t,r)=>({slot:3,...press(t),aim:[132,0],jump:!!r.length&&r.at(-1)[7]===2}));
  return runs;
}
export function check(r,assert){
  // tick, selection, held, press, flash, sim tick, effective slot, hold,
  // shake x/y, then complete runner state
  const shots=rows=>rows.filter(a=>a[4]).map(a=>a[0]);
  for(const rows of Object.values(r))assert(rows.every(a=>a.every(Number.isFinite)));
  assert.deepEqual(shots(r.pistol),[3]);
  assert(r.pistol[3][12]<-.7&&r.pistol[3][29]>0);
  assert.deepEqual(shots(r.shot4),[3,23]);
  for(const n of [5,-1])assert.deepEqual(shots(r['shot'+n]),[3]);
  for(const n of [0,2,3,4]){
    const rows=r['swap'+n];
    assert.equal(rows.findIndex(a=>a[6]===2),n>=3?7:-1);
    assert.deepEqual(shots(rows),[3]);
  }
  assert(r.aim0[6][28]>.01&&r.aim1[6][28]===0&&r.aim2[6][28]>.03);
  assert.deepEqual(shots(r.rifle),Array.from({length:10},(_,i)=>7*i));
  assert.deepEqual(shots(r.mash),[0,20,40,60,80]);
  const b=r.blasttrue,k=b.findIndex(a=>a[7]);
  assert(k>3);
  assert.deepEqual(b.slice(k,k+4).map(a=>a[5]-b[k][5]),[0,0,0,1]);
  assert(b[k+3][13]>12);
  const shake=a=>Math.hypot(a[8],a[9]);
  assert(b.every(a=>shake(a)<=1.501)&&shake(b[k])>1.49&&shake(b[k+10])>0&&shake(b[k+11])===0);
  assert(r.blastfalse.every((a,i)=>!shake(a)&&a[5]===r.blastfalse[0][5]+i));
  console.log('Blast',k,'pistol',shots(r.shot4),'mash',shots(r.mash));
}
