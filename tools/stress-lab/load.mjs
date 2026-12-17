// Matched tank, cell size and presentation. Sample moments every six ticks
// outside the timing window. Track the density of the full-width water curtain.
export async function record(){
  const width=320,height=180,hz=60,end=720,curtain=165,scenes=[];
  // A plan view of measured samples, independent of the game's depth renderer.
  // Dominant particle tint per 4x4 bin, net velocity per 20x20 bin.
  const palette={water:'#4ea7ef',lava:'#ff6c34',sand:'#efd48d',gravel:'#bdad97',
    oil:'#a186d6',basalt:'#858e94'};
  const swatches=Object.keys(palette);
  function map(copy,names){
    const cols=width/4,rows=height/4,channels=swatches.length;
    const tally=new Uint16Array(cols*rows*channels);
    const bins=Array.from({length:width*height/400},()=>[0,0,0]);
    for(let i=0;i<copy.length;i+=5){
      const name=names[copy[i+4]],x=copy[i],y=height-copy[i+1],c=swatches.indexOf(name);
      if(c<0||x<0||y<0||x>=width||y>=height)continue;
      tally[(Math.floor(y/4)*cols+Math.floor(x/4))*channels+c]++;
      const bin=bins[Math.floor(y/20)*(width/20)+Math.floor(x/20)];
      bin[0]++;
      bin[1]+=copy[i+2];
      bin[2]-=copy[i+3];
    }
    const canvas=Object.assign(document.createElement('canvas'),{width:cols,height:rows});
    const ctx=canvas.getContext('2d');
    for(let i=0;i<cols*rows;i++){
      let max=0,win=0,sum=0;
      for(let c=0;c<channels;c++){
        const n=tally[i*channels+c];
        sum+=n;
        if(n>max){max=n;win=c}
      }
      if(!max)continue;
      ctx.fillStyle=palette[swatches[win]];
      ctx.globalAlpha=Math.min(1,.25+sum/20);
      ctx.fillRect(i%cols,Math.floor(i/cols),1,1);
    }
    const arrows=[];
    bins.forEach(([n,x,y],i)=>{
      if(n>=8&&Math.hypot(x,y)/n>.05)arrows.push([i,+(x/n).toFixed(2),+(y/n).toFixed(2)]);
    });
    return {image:canvas.toDataURL(),arrows};
  }
  for(const key of ['pour','mixed']){
    const {v,ids}=await start(width,height);
    const names=Object.fromEntries(Object.entries(ids).map(([name,id])=>[id,name]));
    try{
      const frames=[],samples=[];
      const water=ids.water;
      v.game_seed(500);
      v.set_lighting(true);
      v.set_smoothing(true);
      v.set_tonemap(0);
      if(key==='mixed'){
        v.paint(water,4,4,316,49);
        v.paint(ids.rock,90,91,233,97);
        v.paint(ids.sand,90,97,175,142);
        v.paint(ids.gravel,175,97,233,145);
        v.paint(ids.oil,4,60,75,91);
        v.paint(ids.lava,248,100,301,149);
      }
      let previous;
      for(let t=1;t<=end+1;t++){
        const begin=performance.now();
        if(key==='pour'){
          // Calibrated sheet. frame_rows enters every admitted particle into
          // the plane, removing the pointer's deliberate depth export.
          v.frame_rows(1,4,height-4,width-8,hz,t<=curtain,water);
        }else{
          if(t===60)v.erase(90,91,233,97);
          const hose=t>=96&&t<=215;
          const angle=.65*Math.sin((t-96)/25);
          v.frame(1,160,15,hose,false,12,water,angle,hose?70000:0);
        }
        if(previous?.tick===t-1)previous.depth=v.depth_outflow(water);
        await v.completed();
        const ms=+(performance.now()-begin).toFixed(3);
        if(v.failed()||!(v.vmax()<40)||v.substeps()>=v.substep_cap()||ms>1500)
          throw Error('Unsafe '+[key,t,v.vmax(),v.substeps(),v.failed(),ms]);
        if(t>end)break;
        frames.push([t,ms,v.substeps(),v.vmax()]);
        if(t%6===0||[59,95,curtain,215].includes(t)){
          if(!v.request_print())throw Error('Readback busy');
          await v.completed();
          v.sense();
          await v.completed();
          const [tick,n,sleep,moving,fast,mean,median,p99,max]=v.take_motion().split(' ').map(Number);
          const copy=v.copy();
          if(tick!==t||v.copy_tick()!==t||copy.length!==n*5||!(max<40)||!copy.every(Number.isFinite))
            throw Error('Bad sample '+[key,t,tick,v.copy_tick(),max]);
          const counts={},cells=new Uint8Array(width*height);
          let occupied=0,above=0,outside=0;
          const contacts=[];
          for(let i=0;i<copy.length;i+=5){
            const x=Math.floor(copy[i]),y=Math.floor(copy[i+1]),name=names[copy[i+4]];
            counts[name]=(counts[name]??0)+1;
            if(y>=height){above++;continue}
            if(x<0||x>=width||y<0){outside++;continue}
            if(x<4||x>=width-4||y<4){
              contacts.push([name,...Array.from(copy.subarray(i,i+4),v=>+v.toFixed(5))]);
              continue;
            }
            const index=y*width+x;
            if(!cells[index]){cells[index]=1;occupied++}
          }
          previous={tick,n,sleep,moving,fast,mean,median,p99,max,counts,occupied,above,outside,contacts};
          if(t<=240||t%30===0)Object.assign(previous,map(copy,names));
          samples.push(previous);
          if(!(t%60))console.log(JSON.stringify([key,t,n,counts,max,ms]));
        }
        if(!(t%3))await delay(12);
      }
      const cost=stats(frames.slice(30).map(f=>f[1]));
      scenes.push({key,frames,samples,cost});
    }finally{v.free()}
    await delay(250);
  }
  return {width,height,hz,end,curtain,palette,scenes};
}
export function check({width,curtain,end,scenes},assert){
  assert.equal(scenes.length,2);
  for(const scene of scenes){
    const {key,frames,samples,cost}=scene;
    const {tick,n,moving,mean,max,counts,outside}=samples.at(-1);
    console.log(key,cost,{tick,n,moving,mean,max,counts,outside});
    assert.equal(frames.length,end);
    assert.equal(samples.at(-1).tick,end);
    assert(samples.every(s=>s.n>0&&s.n<65536&&s.max<40));
    assert(samples.every(s=>s.contacts.length===0),'Particle centre inside floor or wall');
    assert(samples.filter(s=>s.image).length>50);
    if(key==='pour'){
      assert(samples.every(s=>s.n===Math.min(s.tick,curtain)*(width-8)&&s.depth===0));
    }else{
      assert(Object.keys(samples[0].counts).length>=5);
      assert(samples.at(-1).depth>0);
    }
  }
}
