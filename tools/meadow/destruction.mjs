// Cut actual anchor cells into admitted particles. Drive the shared runner to escape.
export async function record(){
  const {highlands}=await import('./highlands.js');
  const results={};
  for(const mode of ['slice','cache','bore','flood','blast']){
    const world=highlands(487);
    const [cx,cy]=world.branches[1].entrance;
    if(mode==='cache')world.spawn=[cx,cy+3];
    if(mode==='blast')world.spawn=[675,142];
    const {e,survey,tick}=await lab(world);
    const q=e.policy,ids=e.ids;
    const rows=[];
    let escape=0,turn=false,cleared=0;
    let a=e.read().player;
    function cut(x,y){
      for(const [m,k] of [['sod','turf'],['packed soil','loose soil'],['rock','gravel'],['packed gravel','gravel'],['brick','gravel'],['packed sand','sand']]){
        if(e.matches(m,x,y)&&q.release(x,y,ids[m],ids[k],0,0)){cleared++;return}
      }
    }
    for(let t=0;t<(mode==='slice'?52:350);t++){
      let input={};
      if(mode==='slice'&&t===4)for(const x of [418,442])for(let y=160;y<166;y++)cut(x,y);
      if(mode==='cache'){
        if(t<15)for(let i=-18;i<18;i++)cut(cx+i,cy+3-t);
        if(a[0]>432)turn=true;
        if(turn&&a[0]<cx+6&&!escape)escape=t;
        input={axis:escape&&t>escape+24?1:t<50||escape?0:turn?-1:1,jump:!!escape&&(t===escape+12||t===escape+62),swim:!!escape};
      }
      if(mode==='bore'){
        if(t<53)for(let x=39;x<73;x++)cut(x,55-t);
        input={axis:t>=115?1:0,jump:t===115||t===167,swim:t>=115};
      }
      if(mode==='flood'){
        if(t<135)for(let j=0;j<52;j++)q.pour(ids.water,28+j,86,0,-2);
        input={axis:t>96?1:0,jump:t===98||t===158||t===219,swim:t>97};
      }
      if(mode==='blast'){
        if(t===127)e.spawn([691,44]);
        const shoot=t===4||t===74;
        const dx=(t>=203?674:738)-a[0];
        input={slot:3,pressed:shoot,fire:shoot,aim:[728,88],axis:t>151&&Math.abs(dx)>4?Math.sign(dx):0,
          jump:t===152||t===203,swim:t>=152};
      }
      a=tick(input);
      await e.completed();
      const {particles}=e.read();
      rows.push([t,a[0],a[1],a[5],a[8],a[9],particles,q.snapshot().rejected,cleared]);
    }
    const changed=survey().changed;
    results[mode]={rows,bounds:!changed.length?[]:[Math.min(...changed.map(r=>r[0])),Math.max(...changed.map(r=>r[0])),Math.min(...changed.map(r=>r[1])),Math.max(...changed.map(r=>r[1]))],loss:changed.length,steps:changed.filter(([x,y])=>x>=656&&x<696&&y>=134&&y<140).length,
      plate:e.matches('steel',675,132),cut:cleared};
  }
  return results;
}
export function check(result,assert){
  for(const [mode,{rows:r,loss,steps,plate,cut}] of Object.entries(result)){
    console.log(mode,loss,steps,plate,cut,...[1,2,3,6,7].map(i=>[Math.min(...r.map(a=>a[i])),Math.max(...r.map(a=>a[i])),r.at(-1)[i]]));
  }
  for(const {rows:r} of Object.values(result))assert(r.every(a=>a[3]>0&&a[6]<=18000));
  const {slice,cache,bore,flood,blast}=result;
  for(const r of [slice,cache,bore,blast])assert.equal(r.rows.at(-1)[6],r.loss);
  // At this fence the public counter reflects the previous completed tick.
  for(const {rows} of [cache,bore]){
    for(let i=1;i<rows.length;i++)assert.equal(rows[i][6],rows[i-1][8],'underfoot transfer at '+i);
  }
  assert.equal(slice.loss,150);
  assert(cache.rows.some(a=>a[1]>430&&a[2]<275)&&cache.rows.at(-1)[2]>316&&cache.rows.at(-1)[1]>354);
  assert(bore.cut>1200&&bore.rows.at(-1)[1]>100);
  assert(flood.rows.some(a=>a[6]>=4500&&a[7]>0)&&flood.rows.at(-1)[1]>132);
  assert(blast.steps>0&&blast.plate&&blast.rows.some(a=>a[5]&&a[2]>=133&&a[1]>655&&a[1]<696&&a[0]>202));
}
