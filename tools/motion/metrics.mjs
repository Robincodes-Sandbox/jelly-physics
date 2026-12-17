export const value=(a,k)=>k==='player'?a.entities[0].screen[0]:k==='camera'?a.camera[0]*4:a.layers[k]?.[0];
export function analyse({frames}){
  const r=frames.filter(f=>f.step>=65&&f.step<107);
  if(r.length<5)return [];
  const out=[];
  for(const k of ['camera','player',...Object.keys(r[0].layers)]){
    const xs=r.map(f=>value(f,k)),dt=r.map((f,i)=>i?f.time-r[i-1].time:0);
    const d=xs.slice(1).map((x,i)=>x-xs[i]),v=d.map((x,i)=>x/dt[i+1]);
    const local=d.slice(1).map((x,i)=>Math.abs((v[i+1]-v[i])*dt[i+1]*dt[i+2]/(dt[i+1]+dt[i+2])));
    const jitter=Math.max(...local),reversals=v.filter((x,i)=>i&&x*v[i-1]<-1e-6).length;
    const stops=d.filter((x,i)=>i&&Math.abs(x)>.15&&Math.abs(d[i-1])<.001).length;
    out.push({name:k+' jitter px',value:+jitter.toFixed(3),limit:.15,pass:jitter<=.15,stops,reversals});
  }
  return out;
}

// Resample position at 100 ms intervals before differences. Keep both axes
// so that an instantaneous reversal at constant absolute speed still counts.
export function comfort({frames,width}){
  const pts=frames.filter(f=>f.step>=5);
  let j=0;
  const positions=[];
  for(let time=100;time<=pts.at(-1).time;time+=100){
    while(j<pts.length-1&&pts[j].time<time)j++;
    const a=pts[j-1]??pts[j],b=pts[j],t=(time-a.time)/(b.time-a.time||1);
    positions.push(a.camera.map((x,i)=>x+(b.camera[i]-x)*t));
  }
  const speeds=positions.slice(1).map(([x,y,z],i)=>{
    const [u,v,s]=positions[i],scale=20*(s+z)/width;
    return [(x-u)*scale,(y-v)*scale,5*Math.log(z/s)];
  });
  const diff=r=>r.slice(1).map((v,i)=>v.map((x,j)=>10*(x-r[i][j])));
  const acc=diff(speeds);
  return [speeds,acc,diff(acc)].map((r,i)=>{
    const value=Math.max(...r.map(v=>Math.hypot(...v))),limit=[1.25,8,80][i];
    return {name:['Speed W/s','Acceleration W/s²','Jerk W/s³'][i],value:+value.toFixed(3),limit,pass:value<=limit};
  });
}
