export async function record(){
  const {e,tick,pause}=await lab({key:487,beds:[{x:4,end:764,base:4,top:24}],spawn:[64,24]});
  const arcs=[];
  for(const hold of [1,3,5,6,8,10,12,15,20,30,45]){
    const rows=[];
    for(let t=-4;t<50;t++){
      const a=tick({jump:t===0,swim:t>=0&&t<hold});
      rows.push([t,+a[1].toFixed(2),+a[3].toFixed(3),a[9]]);
      if(t%10===0)await pause();
    }
    const landing=rows.find(([t,,,g])=>t>1&&g)?.[0];
    arcs.push({hold,rise:+(Math.max(...rows.map(r=>r[1]))-rows[3][1]).toFixed(2),landing,rows});
  }
  const buffer=[];
  for(const lead of [3,6,8,10,15]){
    const rows=[];
    for(let t=0;t<96;t++){
      const jump=t===0||t===arcs.at(-1).landing-lead;
      const a=tick({jump,swim:t<28});
      rows.push([t,+a[1].toFixed(2),+a[3].toFixed(2),a[9],+jump]);
      if(t%10===0)await pause();
    }
    buffer.push({lead,launches:rows.filter((r,i)=>r[2]>9&&!(rows[i-1]?.[2]>0)).length,rows});
  }
  return {arcs,buffer};
}
export function check({arcs,buffer},assert){
  console.log(arcs.map(a=>[a.hold,a.rise,a.landing]),buffer.map(b=>[b.lead,b.launches]));
  assert(arcs.every((a,i)=>a.landing&&(!i||a.rise>=arcs[i-1].rise-1)));
  assert(arcs[3].rise/arcs.at(-1).rise<.54&&arcs[3].rise/arcs.at(-1).rise>.4);
  assert(buffer.every(b=>b.launches===(b.lead<=8?2:1)));
}
