// #450. Recreate the shallow, wide Twilight City tank with the preset's actual chambers.
import assert from 'node:assert/strict';
import { chromium } from 'playwright';
import { writeFile } from 'node:fs/promises';
// node tools/chamber-level-check.mjs http://127.0.0.1:8796/ target/chamber-level
const [base='http://127.0.0.1:8796/',output='target/chamber-level']=process.argv.slice(2);
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const report={},errors=[];
try {
  for(const name of (process.env.CASES||'clear,blocks').split(',')){
    const page=await browser.newPage({reducedMotion:'reduce',ignoreHTTPSErrors:true});
    const url=new URL('?level-check&backdrop=city',base).href;
    page.on('pageerror',e=>errors.push(e.message));
    page.on('console',m=>{
      if(m.type()==='error'||/device lost|While validating/i.test(m.text()))errors.push(m.text());
      if(m.text().startsWith('sample'))console.log(name,m.text());
    });
    await page.route(url,r=>r.fulfill({contentType:'text/html',body:'<div><canvas></canvas></div>'}));
    await page.goto(url);
    const {samples,image}=await page.evaluate(run,{base,name});
    report[name]=samples;
    await writeFile(output+'-'+name+'.png',Buffer.from(image.split(',')[1],'base64'));
    await writeFile(output+'.json',JSON.stringify(report)+'\n');
    await page.close();
  }
} finally {await browser.close();}
assert.deepEqual(errors,[]);
for(const [name,samples] of Object.entries(report)){
  const tail=samples.slice(-5);
  const wet=samples.filter(r=>r.tick>120);
  assert.ok(wet.length>=5 && wet.every(r=>r.count===38400),name+' water census');
  // Eight pixels is one sleep region. Check the entire tank including the walls,
  // and require the two end quarters to agree within two pressure cells.
  for(const r of tail){
    const endDiff=Math.abs(r.heights.slice(0,10).reduce((a,h,i)=>a+h-r.heights[30+i],0))/10;
    assert.ok(r.spread<=8 && endDiff<=4,name+' tick '+r.tick+' spread '+r.spread+' px, end difference '+endDiff+' px');
    assert.ok(r.rms<0.03 && r.top<=Math.max(...r.heights)+4,name+' still moving or spraying at '+r.tick);
  }
  assert.ok(tail.at(-1).sleep[2]>0 && tail.at(-1).sleep[0]===0,name+' did not settle');
  const falling=wet[0];
  const gravity=9.81*(falling.tick-120)/60;
  assert.ok(Math.abs(falling.drop-gravity)<0.2,name+' free fall '+falling.drop+' m/s vs '+gravity);
  if(name==='blocks'){
    // Between impact and rest a mask update must not launch a plume above the release height.
    assert.ok(wet.filter(r=>r.frame>=180).every(r=>r.overLava<124), 'spray over the lava cube');
  }
}

async function run({base,name}){
  const gpu=await import(new URL('viewer/gpu/jp_webgpu.js',base));await gpu.default();
  const {layPlayground}=await import(new URL('viewer/playgrounds.js',base));
  const sky=await import(new URL('viewer/backdrop.js',base));
  const c=document.querySelector('canvas'),w=c.width=488,h=c.height=184,s=.0375;
  let q;
  const submit=GPUQueue.prototype.submit;
  GPUQueue.prototype.submit=function(...a){q=this;return submit.apply(this,a);};
  const v=await gpu.GpuView.create_sandbox(c,w-8,h-4,s,s,98000);
  v.game_world(w,h);
  sky.attach(c,v,w,h,s);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  if(name==='blocks')layPlayground('@chamber',v,w,h,4);
  else v.paint(ids.water,4,4,w-4,35);
  const samples=[];
  let peak=0,overLava=0;
  for(let t=1;t<=1200;t++){
    // Let the cubes land. Release a fixed amount of water from the upper left
    // and a shorter sheet at right, so the crest has to cross all three cubes.
    if(t===121){
      v.paint(ids.water,4,60,304,124);
      v.paint(ids.water,304,60,w-4,84);
    }
    v.sense();v.step(0,0,false,false,0,0,0,0);
    let timer;
    try{
      await Promise.race([q.onSubmittedWorkDone(),new Promise((_,reject)=>{
        timer=setTimeout(()=>reject(Error('GPU stalled at tick '+t)),1500);
      })]);
    }finally{clearTimeout(timer);}
    peak=Math.max(peak,v.body_speed(),v.vmax());
    if(v.failed()||v.substeps()>=v.substep_cap()||!(peak<32))throw Error('unstable tick '+t);
    // Watch for spray across the width of the middle chamber at 20 Hz.
    // Save the peak since the previous surface sample, including detached drops.
    if(t%3 && t!==136)continue;
    const p=v.copy();
    for(let i=0;i<p.length;i+=5){
      if(p[i+4]===ids.water && Math.abs(p[i]-244)<24)overLava=Math.max(overLava,Math.floor(p[i+1]));
    }
    if(t%30 && t!==136)continue;
    const cubes=v.gelatin_state();
    if(cubes[0] || !cubes.every(Number.isFinite) || cubes.length!==(name==='blocks'?68:2))throw Error('lost chamber '+t);
    const bins=new Uint16Array(40*h);
    let count=0,energy=0,top=0,fall=0,fallCount=0;
    if(t-v.copy_tick()>3 || v.copy_tick()<=0 || v.copy_tick()>=t)throw Error('stale readback '+t);
    for(let i=0;i<p.length;i+=5)if(p[i+4]===ids.water){
      const x=Math.floor((p[i]-4)/12),y=Math.floor(p[i+1]);
      if(Math.abs(p[i]-244)<24 && y>=90){fall-=p[i+3];fallCount++;}
      if(x>=0&&x<40&&y>=0&&y<h)bins[x*h+y]++;
      energy+=p[i+2]**2+p[i+3]**2;count++;top=Math.max(top,y);
    }
    // Highest consecutive pair of half-full rows in each 12 px strip filters out stray particles.
    const heights=Array.from({length:40},(_,x)=>{
      for(let y=h-1;y>=1;y--)if(bins[x*h+y]>=6&&bins[x*h+y-1]>=6)return y+1;
      return 0;
    });
    const spread=Math.max(...heights)-Math.min(...heights);
    const rms=+Math.sqrt(energy/count).toFixed(4);
    const centres=[...cubes].slice(2).filter((_,i)=>i%22<2).map(Math.round);
    const drop=t===136?+(fall/fallCount).toFixed(3):undefined;
    samples.push({frame:t,tick:v.copy_tick(),count,heights,spread,top,overLava,drop,rms,peak:+peak.toFixed(3),centres,sleep:[...v.settle_counts()].slice(0,3)});
    console.log('sample',t,count,spread,top,rms,drop??0,heights.filter((_,i)=>i%5===0).join(','),centres.join(','));
    peak=0;overLava=0;
  }
  v.present();sky.refract(v,0,0,w,h);
  const frame=document.createElement('canvas');frame.width=w*3;frame.height=h*3;
  const g=frame.getContext('2d');g.scale(3,3);g.imageSmoothingEnabled=false;
  sky.under(g,w,h);g.drawImage(c,0,0);
  return {samples,image:frame.toDataURL()};
}
