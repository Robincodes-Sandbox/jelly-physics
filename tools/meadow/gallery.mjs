// Remove the two load paths through the same release API as the cutter.
// The other rooms start untouched and the player must escape by movement.
export async function record(){
  const {highlands}=await import('./highlands.js');
  const world=highlands(487);
  world.spawn=[337,128];
  const {e,survey,tick}=await lab(world);
  const {policy:q,ids}=e;
  const cut=(x,y)=>q.release(x,y,ids['packed soil'],ids['loose soil'],0,0);
  const rows=[];
  for(let t=0;t<240;t++){
    if(t===5||t===22)for(let y=160;y<166;y++)if(!cut(t===5?409:451,y))throw Error('support '+y);
    if(t>=66&&t<90||t>=104&&t<133){
      const wet=t<90,x=wet?203:578,y=(wet?54:52)-(t-(wet?66:104));
      for(let j=-3;j<=3;j++)for(const [solid,loose] of [['packed soil','loose soil'],['sod','turf'],['rock','gravel'],['packed gravel','gravel'],['brick','gravel']]){
        if(e.matches(solid,x+j,y))q.release(x+j,y,ids[solid],ids[loose],j*1.5,4);
      }
    }
    const a=tick({axis:t>48&&t<158?1:0,jump:t===118||t===156||t===194,swim:t%38<27});
    await e.completed();
    const p=e.copy(),by={};
    for(let j=4;j<p.length;j+=5)by[p[j]]=(by[p[j]]||0)+1;
    rows.push([t,a[0],a[1],a[5],a[8],a[9],p.length/5,by[ids.sand]||0,by[ids.water]||0,by[ids.lava]||0,q.snapshot().rejected]);
  }
  return {rows,cut:survey().changed.length};
}
export function check({rows,cut},assert){
  console.log(rows.filter((r,i)=>[20,48,98,118,140,160,210,239].includes(i)),cut);
  assert(rows[20][7]===0&&rows[48][7]===246);
  assert(rows.every(r=>r[3]>0&&!r[4]));
  assert(rows.some(r=>r[8]>=20&&r[9]>=20));
  assert(cut>=260);
  assert(rows.some(a=>a[2]>180));
}
