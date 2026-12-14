// Replay selected input traces on both builds. Each video frame comes from the renderer.
import {createRequire} from 'node:module';
import {readFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [before,after,from='C0',to='C1']=process.argv.slice(2);
const scale=JSON.parse(readFileSync('docs/controls/data/'+to+'-ticks.json')).scale??.015;
const read=tag=>JSON.parse(readFileSync('docs/controls/data/'+tag+'-ticks.json')).traces;
const scenes=['jump-1','jump-40','corner','edge-5','buffer-5','turn'];
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const size={width:1000,height:490};
const page=await browser.newPage({viewport:size,recordVideo:{dir:'target',size},ignoreHTTPSErrors:true});
try {
  const url=new URL('?motion-film',after).href;
  await page.route(url,route=>route.fulfill({contentType:'text/html',body:`
    <style>body{margin:0;background:#14151b;color:#fff;font:18px monospace;text-align:center}
    main{display:flex;justify-content:space-around}canvas{width:480px;height:390px;image-rendering:pixelated}p{margin:10px;color:#ffcf71}</style>
    <p id="name">Workshop</p><main><div>${from}<BR><canvas></canvas></div><div>${to}<BR><canvas></canvas></div></main>`}));
  await page.goto(url);
  const errors=await page.evaluate(async ({bases,sets,scenes,scale})=>{
    const views=[], errors=[];
    for(const [i,c] of [...document.querySelectorAll('canvas')].entries()){
      const mod=await import(new URL('viewer/gpu/jp_webgpu.js',bases[i])); await mod.default();
      const input=document.createElement('canvas');
      input.width=320;input.height=260;
      const v=await mod.GpuView.create_sandbox(input,312,256,scale,scale,50000);
      v.game_world(320,260);v.set_lighting(false);
      c.width=320;c.height=260;
      const rock=JSON.parse(v.materials()).find(m=>m.name==='rock').id;
      views.push({v,input,rock,ctx:c.getContext('2d')});
    }
    for(const scene of scenes){
      const edge=scene.startsWith('edge'), drop=scene.startsWith('buffer');
      for(const {v,rock} of views){
        v.reset();v.erase(4,4,316,256);v.sense();v.step(0,0,false,false,0,0,0,0);
        v.sense();v.step(0,0,false,false,0,0,0,0);
        v.paint(rock,4,4,edge?100:316,edge?102:20);
        if(scene==='corner')v.paint(rock,71,68,114,80);
        v.spawn_runner(64,drop?207:edge?120:38);
      }
      for(let tick=0;tick<(edge?68:drop?74:55);tick++){
        const visible=tick>=(edge||drop?28:0);
        document.querySelector('#name').textContent=scene+'    /    tick '+tick;
        for(const [idx,{v,input,ctx}] of views.entries()){
          const r=sets[idx][scene][tick];
          v.runner_swim(!!r[3]);v.runner_input(r[1],!!r[2],false,254,60,false,4);
          v.sense();v.step(0,0,false,false,0,0,0,0);
          const a=v.runner_state();
          if(!a.length||v.failed()||v.substeps()>=v.substep_cap())throw Error(scene+' unsafe');
          if(Math.abs(a[0]-r[5])>.01||Math.abs(a[1]-r[6])>.01)errors.push([scene,idx,tick,a[0],r[5],a[1],r[6]]);
          if(visible){
            v.present();
            ctx.drawImage(input,0,0);
          }
        }
        await new Promise(requestAnimationFrame);
        if(visible)await new Promise(resolve=>setTimeout(resolve,32));
      }
    }
    return errors;
  },{bases:[before,after],sets:[read(from),read(to)],scenes,scale});
  assert.deepEqual(errors.slice(0,3),[]);
}finally{
  await page.close();
  await page.video().saveAs('docs/controls/shots/'+to+'-compare.webm');
  await browser.close();
}
