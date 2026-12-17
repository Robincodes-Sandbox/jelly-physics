// Same integer tick inputs at three synthetic display cadences. Real stalls in
// the delayed control. Display time never rounds the simulation timestep.
export async function record(){
  const runs=[],width=192,height=124,hz=60,end=240;
  for(const [preset,fps,stall] of [
    [2,60,0],[2,60,0],[2,60,80],[1,30,0],[1,60,0],[1,144,0],
    [2,30,0],[2,144,0],[3,30,0],[3,60,0],[3,144,0]
  ]){
    const {v,ids,hash}=await start(width,height);
    try{
      v.game_seed(500);
      // public/viewer/viewer.js applyQuality, smoothing enabled, HDR override off.
      v.set_lighting(preset!==1);
      v.set_smoothing(preset!==1);
      v.set_tonemap(preset===3?2:0);
      v.paint(ids.water,4,4,188,14);
      v.paint(ids.sand,50,33,110,47);
      v.paint(ids.rock,112,4,128,22);
      const samples=[],frames=[],cost=[],stepCounts=[0,0,0];
      let t=0;
      for(let f=1;f<=fps*end/hz;f++){
        const target=Math.floor(f*hz/fps),steps=target-t;
        const pause=stall&&t%60===30?stall:0;
        if(pause)await delay(pause);
        const startMs=performance.now();
        while(t<target){
          ++t;
          v.step(70+t*.42,9,t<=132,t>166&&t<=174,12,ids.water,0,0);
          await v.completed();
          if(v.failed()||!(v.vmax()<40)||v.substeps()>=v.substep_cap()||performance.now()-startMs>1500)
            throw Error('Simulation guard '+[t,v.failed(),v.vmax(),v.substeps()]);
        }
        v.present();
        await v.completed();
        const elapsed=+(performance.now()-startMs).toFixed(3);
        if(elapsed>1800)throw Error('GPU stall');
        cost.push(elapsed);
        stepCounts[steps]++;
        frames.push([t,steps,elapsed,pause]);
        if(steps&&t%12===0)samples.push(await hash());
        if(f%4===0)await delay(8);
      }
      runs.push({fps,preset,stall,stepCounts,samples,cost:stats(cost.slice(Math.ceil(fps/2))),frames});
      console.log([preset,fps,stall,samples.at(-1)].join(' '));
    }finally{v.free()}
    await delay(100);
  }
  const mismatches=runs.map(run=>run.samples.filter((h,i)=>h!==runs[0].samples[i]).length);
  return {width,height,hz,end,runs,mismatches};
}

export function check({runs,mismatches,end,hz},assert){
  assert.equal(runs.length,11);
  for(const run of runs){
    assert.equal(run.samples.length,end/12);
    assert(run.samples.every((h,i)=>h.startsWith((i+1)*12+' ')));
    assert.equal(run.frames.length,end*run.fps/hz);
    assert.equal(run.stepCounts[1]+2*run.stepCounts[2],end);
  }
  assert.deepEqual(mismatches,Array(runs.length).fill(0));
}
