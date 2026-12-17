// Drive the actual sandbox allocation, then issue the same fixed world commands.
// Keep the UI loop stopped so the test owns all input ticks and presentations.
import {chromium} from 'playwright';
import {writeFile,mkdir} from 'node:fs/promises';
import assert from 'node:assert/strict';
const [base,out='target/quality',mode='after']=process.argv.slice(2);
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const samples=[];
try{
  for(const [quality,hz,slow] of [[1,60],[2,60],[2,30],[2,144],[1,30,true],[2,144,true],[3,60]]){
    if(mode==='before'&&slow)continue;
    const p=await b.newPage({viewport:{width:1100,height:730}});
    const errors=[];
    p.on('pageerror',e=>errors.push(e.message));
    p.on('console',m=>{if(m.type()==='error'||/While validating|device lost/.test(m.text()))errors.push(m.text().slice(0,160))});
    if(slow){
      const c=await p.context().newCDPSession(p);
      await c.send('Emulation.setCPUThrottlingRate',{rate:4});
    }
    await p.addInitScript(q=>{
      localStorage.setItem('jp.prefs',JSON.stringify({v:1,density:String(q),quality:String(q),scale:'2.5'}));
      const raf=window.requestAnimationFrame.bind(window);
      window.requestAnimationFrame=f=>f.name==='frame'?0:raf(f);
    },quality);
    await p.goto(base+'?full&threads=1');
    await p.waitForFunction(()=>window.jpDebug?.view(),null,{timeout:15000});
    const run=await p.evaluate(async({hz,slow})=>{
      const v=jpDebug.view(),name=document.querySelector('#res .now').textContent;
      const wait=ms=>new Promise(resolve=>setTimeout(resolve,ms));
      const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
      const cells=v.occupancy().length;
      const rows=[];
      let shown=0;
      v.paint(ids.water,16,4,146,23);
      v.paint(ids.gravel,70,52,84,60);
      for(let t=1;t<=90;t++){
        v.step(0,0,false,false,0,0,0,0);
        if(v.failed()||v.substeps()>=v.substep_cap()||!(v.vmax()<40))throw Error('unsafe '+t);
        while(shown<Math.floor(t*hz/60)){v.present();shown++}
        if(v.completed)await v.completed();
        else if(t%3===0)await wait(2);
        if(slow)await wait(19);
        if(t%15===0){
          if(!v.request_print())throw Error('copy busy');
          let hash='';
          for(let n=0;!hash&&n<150;n++){await wait(2);hash=v.take_print()}
          if(!hash)throw Error('missing GPU state');
          rows.push([t,hash,v.substeps(),v.vmax()]);
        }
      }
      return {name,cells,shown,rows};
    },{hz,slow});
    samples.push({quality,hz,slow:!!slow,...run});
    console.log(quality,hz,!!slow,run.name,run.cells,run.rows.at(-1));
    await p.close();
    assert.deepEqual(errors,[]);
  }
  await mkdir(out,{recursive:true});
  await writeFile(out+'/sandbox-'+mode+'.json',JSON.stringify(samples)+'\n');
  for(const a of samples){
    assert.equal(a.name.trim().toLowerCase(),['','low','high','ultra'][a.quality]);
    assert.equal(a.cells,samples[0].cells);
    assert.deepEqual(a.rows,samples[0].rows);
  }
}finally{await b.close()}
