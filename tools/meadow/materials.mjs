export async function record(){
  const cases=[];
  for(const slot of [6,7,8]){
    const {e,tick,pause,survey}=await lab({key:487,beds:[
      {x:4,end:764,base:4,top:24},{x:151,end:184,base:24,top:112}],spawn:[64,24]});
    const rows=[];
    for(let t=0;t<210;t++){
      while(!e.ready())await pause();
      const fire=t>=6&&t<106;
      const a=tick({slot,fire,pressed:t===6,aim:[160,47]});
      const copy=e.copy();
      let far=0,high=0,low=144,loose=0;
      for(let j=0;j<copy.length;j+=5){
        far=Math.max(far,copy[j]);
        high=Math.max(high,copy[j+1]);
        low=Math.min(low,copy[j+1]);
        if([e.ids.turf,e.ids['loose soil']].includes(copy[j+4]))loose++;
      }
      const {emitted,bursts,chips}=e.kit.totals;
      rows.push([t,+fire,bursts,emitted,chips,copy.length/5,loose,+far.toFixed(2),+high.toFixed(2),+low.toFixed(2),a[5],e.policy.snapshot().rejected]);
      if(t%3===0)await pause();
    }
    cases.push({slot,rows,changed:survey().changed});
  }
  return cases;
}
export function check(cases,assert){
  for(const {slot,rows,changed} of cases){
    const last=rows.at(-1),far=Math.max(...rows.map(r=>r[7]));
    console.log({slot,last,far,ground:changed.length,hit:rows.find(r=>r[4])?.[0]});
    assert.equal(last[2],slot===6?25:slot===7?1:100);
    assert(last[3]>0&&far>=117&&far<184&&last[11]===0);
    assert.equal(last[4],changed.length);
    assert.equal(last[5],last[3]+last[4]);
    assert.equal(last[6],last[4]);
    if(slot===8){
      assert(last[4]>4&&changed.every(([x,y])=>x>=151&&x<184&&y>=24));
      assert(rows.find(r=>r[4])[0]>10);
    }else assert.equal(last[4],0);
  }
}
