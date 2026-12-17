// Physical bands stay visible even when a regression is already ticketed.
const series={
  kinetic:['Kinetic energy','J'],rms:['RMS speed','m/s'],asleep:['Sleeping','%'],
  settled:['Viewer settled','0/1'],residual:['Residual energy','% peak'],
  spread:['Max surface spread','px'],levelCreep:['Strip drift in 1 s','px'],
  angle:['Formed flanks','°'],anglePeakSplit:['Original peak split','°'],drift:['Centroid drift in 1 s','px'],
  churn:['Changed occupancy','fraction'],shimmer:['Changed RGBA','px'],
  mass:['Particle mass','kg'],n:['Stock','particles'],depth:['Left in depth','particles'],
  balance:['Missing in closed system','particles'],requests:['Drain requests',''],
  netOut:['Net export','particles'],emitted:['Source','particles'],
  mean:['Mean speed','m/s'],p99:['p99 speed','m/s'],peak:['Peak speed','m/s'],
  moving:['Over 0.05 m/s','particles'],potential:['Potential energy','J'],
  elapsed:['Since release','s'],different:['Replay mismatch','0/1'],
  wallMs:['Capture cost incl. PNG','ms']
};
const round=v=>+v.toFixed(6);
const max=(a,k)=>Math.max(...a.map(x=>x[k]));
const limits={rms:.025,windowS:7,creepPx:.05,levelPx:2,stripDriftPx:.5,asleepPct:50};
export function judge(data){
  const {frames:f,key,hz,stock,events,fps,end}=data;
  const drain=key==='lava',liquid=drain||key==='water',blast=key==='explosion';
  const last=f.at(-1),release=blast?events[0]?.tick:end;
  if(!release||last.tick-release<hz*limits.windowS)throw Error('Missing disturbance or tail');
  const peak=max(f,'kinetic'),closed=f.find(a=>a.tick===end);
  const tail=f.slice(-fps-1);
  for(const [i,a] of f.entries()){
    const b=f[i-fps];
    a.elapsed=(a.tick-release)/hz;
    a.residual=peak?round(100*a.kinetic/peak):0;
    if(b){
      a.drift=round(Math.hypot(a.x-b.x,a.y-b.y));
      if(liquid)a.levelCreep=round(Math.max(...a.levels.map((v,j)=>Math.abs(v-b.levels[j]))));
    }
    if(drain){
      a.netOut=stock+a.emitted-a.n;
      if(a.tick>=end)a.balance=closed.n-a.n;
    }else{
      delete a.requests;
      a.balance=stock+a.emitted-a.n-a.depth;
    }
  }
  const metrics=[];
  const check=(name,value,limit,pass)=>metrics.push({name,value,limit,pass});
  const atMost=(name,value,limit)=>check(name,round(value),'≤ '+limit,value<=limit);
  atMost('Replay hash mismatches',f.filter(a=>a.different).length,0);
  const effect=blast?events[0].thrown:key==='collapse'?f.find(a=>a.tick===end).y-last.y:last.emitted;
  check(blast?'Thrown grains':key==='collapse'?'Fall (px)':'Source count',round(effect),'> 0',effect>0);
  const closedFrames=drain?f.filter(a=>a.tick>=end):f;
  atMost(drain?'Stock change after shutdown':'Missing or extra particles',
    Math.max(...closedFrames.map(a=>Math.abs(a.balance))),0);
  if(drain)check('Net out while open',last.netOut,'> 0',last.netOut>0);
  const after=f.filter(a=>a.tick>=release);
  const quiet=after[after.findLastIndex(a=>a.rms>limits.rms)+1];
  const stable=quiet&&last.tick-quiet.tick>=hz;
  check('Settle time (s)',stable?round(quiet.elapsed):'No 1 s hold','≤ '+limits.windowS,!!stable&&quiet.elapsed<=limits.windowS);
  const budget=.5*last.mass*limits.rms**2;
  atMost('Final second peak KE (J)',max(tail,'kinetic'),round(budget));
  atMost('Final second RMS (m/s)',max(tail,'rms'),limits.rms);
  check('Sleeping at end (%)',last.asleep,'≥ '+limits.asleepPct,last.asleep>=limits.asleepPct);
  atMost('Centroid creep (px/s)',last.drift,limits.creepPx);
  if(liquid){
    atMost('Final second spread (px)',max(tail,'spread'),limits.levelPx);
    atMost('Last second strip drift (px)',last.levelCreep,limits.stripDriftPx);
  }else{
    atMost('Grain image changes (px)',max(tail.slice(1),'shimmer'),0);
    atMost('Occupancy change (fraction)',max(tail.slice(1),'churn'),.001);
    if(!blast)check('Repose (°)',last.angle??'No flank','28–38',last.angle>=28&&last.angle<=38);
  }
  const charts=Object.entries(series).filter(([k])=>f.some(a=>k in a)).map(([key,[label,unit]])=>({key,label,unit}));
  const start=f.findIndex(a=>a.tick>=(blast?release+4:key==='collapse'?end+20:end-16));
  const note=drain?'The outlet count is inferred while open. Mass checks start at shutdown.':
    liquid?'Surface movement includes intentional lapping.':'Zero in the slope chart before a fit means no formed flanks.';
  const scope='WebGPU sandbox · 37.5 mm/px · 60 steps/s · 15 Hz simulation samples. Arrows are 8 px bin means in px/s. Capture cost includes readbacks and PNG. '+note;
  return {...data,start,release,scope,metrics,charts};
}
