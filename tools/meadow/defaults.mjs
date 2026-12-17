export async function record(){
  const samples=[];
  const frame=()=>new Promise(requestAnimationFrame);
  for(const path of ['../viewer/gpu/','./gpu/']){
    const api=await import(path+'jp_webgpu.js');
    await api.default();
    const canvas=Object.assign(document.createElement('canvas'),{width:384,height:216});
    const v=await api.GpuView.create_sandbox(canvas,376,212,.0375,.0375,65536);
    v.game_world(384,216);
    const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
    v.paint(ids.water,4,4,157,40);
    v.paint(ids.sand,100,65,135,85);
    const hashes=[],intervals=[];
    let prior=0;
    for(let t=1;t<=360;t++){
      const now=await frame();
      if(prior&&t>35)intervals.push(+(now-prior).toFixed(3));
      prior=now;
      v.frame(1,0,0,false,false,0,0,0,0);
      if(v.failed()||v.substeps()>=v.substep_cap()||!(v.vmax()<40))throw Error('unstable');
      if(t%60===0){
        if(!v.request_print())throw Error('copy busy');
        let h='';
        for(let i=0;i<100&&!h;i++){await frame();h=v.take_print()}
        if(!h)throw Error('no hash');
        hashes.push(h);
        prior=0;
      }
    }
    const sorted=intervals.slice().sort((a,b)=>a-b);
    samples.push({path,hashes,intervals,p50:sorted[Math.floor(sorted.length*.5)],p95:sorted[Math.floor(sorted.length*.95)]});
    v.free();
  }
  return samples;
}
export function check([base,next],assert){
  console.log(base.hashes,next.hashes,base.p50,next.p50,base.p95,next.p95);
  assert.deepEqual(next.hashes,base.hashes);
  assert(next.p95<=base.p95*1.15+1);
}
