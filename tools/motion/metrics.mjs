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
    out.push({name:k+' jitter px',value:+jitter.toFixed(3),limit:.15,pass:jitter<=.15&&!reversals&&!stops,stops,reversals});
  }
  const active=frames.filter(f=>f.step>5);
  const error=(id,axis,phases)=>{
    let peak=0,n=0,stalls=0;
    const ticks=new Map();
    for(const f of active){
      const e=f.entities.find(e=>e.id===id);
      if(!e)continue;
      ticks.set(f.tick,e.sim[axis]);
      if(!phases.includes(f.phase)||!ticks.has(f.tick-1))continue;
      const p=ticks.get(f.tick-1),v=e.sim[axis]-p;
      if(Math.abs(v)<.1)continue;
      const d=Math.abs(p+v*f.alpha-e.draw[axis]);
      peak=Math.max(d,peak);n++;
      if(Math.abs(e.draw[axis]-e.sim[axis])<.0001&&f.alpha<.99)stalls++;
    }
    if(n)out.push({name:id+' '+phases.join('/')+' error · cells',value:+peak.toFixed(4),limit:.001,pass:peak<=.001&&!stalls,stops:stalls});
  };
  error('player',1,['jump','fall']);error('player',0,['sprint','turn','stop']);
  const shot=active.find(f=>f.phase==='grenade'&&f.entities[3])?.entities[3];
  if(shot){
    error(shot.id,0,['grenade']);
    const i=active.findIndex(f=>f.entities[3]?.id===shot.id);
    const f=active[i];
    if(i>0&&active[i-1].tick===f.tick-1){
      const delta=Math.hypot(...shot.draw.map((v,k)=>v-shot.sim[k]*f.alpha-f.entities[2].sim[k]*(1-f.alpha)));
      out.push({name:'Launch error · cells',value:+delta.toFixed(4),limit:.001,pass:delta<=.001});
    }
  }
  if(active.some(f=>f.alphaBounds)){
    const blanks=active.filter(f=>!f.alphaBounds?.[4]).length;
    out.push({name:'Empty actor crops',value:blanks,limit:0,pass:!blanks});
    const feet=Math.max(...active.map(f=>Math.abs(f.alphaBounds[3]+1-f.entities[0].screen[1])));
    out.push({name:'Sprite soles · px',value:+feet.toFixed(3),limit:1,pass:feet<=1});
    const first=frames[0],jump=Math.abs(first.entities[0].screen[0]-frames[5].entities[0].screen[0]);
    out.push({name:'Startup x shift px',value:+jump.toFixed(3),limit:1,pass:jump<1});
  }
  return out;
}

// Resample position at 100 ms intervals before differences. Keep both axes
// so that an instantaneous reversal at constant absolute speed still counts.
export function comfort(data){
  const peak=windowed(data,0);
  for(let offset=1;offset<100;offset++){
    const run=windowed(data,offset);
    run.forEach((m,i)=>{if(m.value>peak[i].value)peak[i]=m});
  }
  return peak;
}
function windowed({frames,width,height=576},offset){
  const pts=frames.filter(f=>f.step>=5);
  let j=0;
  const positions=[];
  for(let time=100+offset;time<=pts.at(-1).time;time+=100){
    while(j<pts.length-1&&pts[j].time<time)j++;
    const a=pts[j-1]??pts[j],b=pts[j],t=(time-a.time)/(b.time-a.time||1);
    positions.push(a.camera.map((x,i)=>x+(b.camera[i]-x)*t));
  }
  const speeds=positions.slice(1).map(([x,y,z],i)=>{
    const [u,v,s]=positions[i],scale=5*(s+z)*height/144/width;
    return [(x-u)*scale,(y-v)*scale,5*Math.log(z/s)];
  });
  const diff=r=>r.slice(1).map((v,i)=>v.map((x,j)=>10*(x-r[i][j])));
  const acc=diff(speeds);
  return [speeds,acc,diff(acc)].map((r,i)=>{
    const value=Math.max(...r.map(v=>Math.hypot(...v))),limit=[1.25,8,80][i];
    return {offset,name:['Speed W/s','Acceleration W/s²','Jerk W/s³'][i],value:+value.toFixed(3),limit,pass:value<=limit};
  });
}
