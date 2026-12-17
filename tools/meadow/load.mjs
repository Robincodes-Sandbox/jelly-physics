// Real anchored fields. Time simulation + presentation through GPU completion
// separately from the display clock, so a 120 Hz host cannot hide work.
export async function record(){
  const {highlands}=await import('./highlands.js');
  const {trail}=await import('./trail.js');
  const {width,height}=await import('./world.js');
  const out=[];
  for(let i=0;i<16;i++){
    const world=highlands((487+(i%8)*2654435761)>>>0);
    const prior=performance.now();
    const {e,tick,survey}=await lab(world);
    await e.completed();
    const setup=performance.now()-prior;
    const start=survey(),frames=[];
    const label=document.createElement('span');
    const guide=trail(label,Object.assign(document.createElement('canvas'),{width,height}),world.branches);
    const cues=[];
    for(const {secret:[x,y]} of world.branches){
      guide([x,y,0,0,0,100,0,0,0,1],0);
      cues.push(label.title);
    }
    guide([715,331,0,0,0,100,0,0,0,0],0);
    cues.push(label.title);
    for(let t=0;t<80;t++){
      const begin=performance.now();
      const a=tick({axis:1,jump:i>=8&&t===41,swim:i>=8&&t>40&&t<65});
      await e.completed();
      frames.push([t,+(performance.now()-begin).toFixed(3),e.read().particles,e.policy.snapshot().used,a[0],a[1],a[5]]);
    }
    out.push({highJump:i>=8,key:world.key,cues,setup,cells:start.total,initial:start.intact,frames});
  }
  return out;
}
export function check(out,assert){
  const times=[];
  for(const r of out){
    const a=r.frames.slice(10).map(v=>v[1]).sort((x,y)=>x-y);
    times.push(...a);
    console.log(r.key,r.cells,Math.round(r.setup),a[66],r.frames.at(-1).slice(2));
    assert(r.cells===r.initial&&r.cells>80000);
    assert(r.frames.every(f=>f[1]>=0&&f[2]===0&&f[3]===0&&f[6]>=(r.highJump?95:100)));
    assert(r.cues[0].includes('Secrets 1 / 2')&&r.cues[1].includes('Secrets 2 / 2')&&r.cues[2]==='Summit reached');
  }
  assert(out.some(r=>r.highJump&&r.frames.at(-1)[6]<100));
  times.sort((a,b)=>a-b);
  console.log('GPU completion ms',times[560],times[1064],times.at(-1));
  assert.equal(times.length,1120);
}
