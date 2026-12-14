// Run the shipped setup, including all patrols, deck joints and moving obstacles.
import {createRequire} from 'node:module';
import {writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [base,tag]=process.argv.slice(2);
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const routes={};
try{
  const page=await browser.newPage();
  const url=new URL('?routes',base).href;
  await page.route(url,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
  await page.goto(url);
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  for(const [name,w,h] of [['desktop',382,240],['phone',164,308]]){
    for(const mode of ['left','right',...(name==='desktop'?['tap','short','full','return']:[])]){
      const key=name+'-'+mode;
      const {rows,pics}=await page.evaluate(route,{base,w,h,mode});
      routes[key]=rows;
      for(const [n,img] of Object.entries(pics))await writeFile('docs/controls/shots/'+tag+'-route-'+key+'-'+n+'.png',Buffer.from(img.split(',')[1],'base64'));
      console.log(key,rows.filter(r=>r[0]%15===0).map(r=>r.slice(4,7).map(Math.round).join('/')).join(' '));
    }
  }
  assert.deepEqual(errors,[]);
  await writeFile('docs/controls/data/'+tag+'-routes.json',JSON.stringify({fields:'tick axis press held x y grounded vx vy health cubeX cubeTop bots',routes})+'\n');
}finally{await browser.close();}

async function route({base,w,h,mode}){
  const mod=await import(new URL('viewer/gpu/jp_webgpu.js',base));
  if(!window.initialised){await mod.default();window.initialised=true;}
  const {layPlayground}=await import(new URL('viewer/playgrounds.js',base));
  const c=document.createElement('canvas');
  c.width=w;c.height=h;
  const sub=GPUQueue.prototype.submit;
  let q;
  GPUQueue.prototype.submit=function(...args){q=this;return sub.apply(this,args);};
  const v=await mod.GpuView.create_sandbox(c,w-8,h-4,.0375,.0375,50000);
  v.game_world(w,h);
  layPlayground('@workshop',v,w,h,4);
  const rows=[],pics={};
  let jump=-1,returning=false;
  const dir=mode==='left'?-1:1,climb=['tap','short','full'].includes(mode);
  try{
    const loop=mode==='return';
    for(let i=0;i<(loop?255:188);i++){
      const before=v.runner_state(),gel=v.gelatin_state();
      if(loop&&!returning&&before[0]>359&&before[9]&&before[1]<79){
        returning=true;jump=-1;
      }
      const travel=returning?-1:dir;
      if((climb||loop)&&jump<0&&before[9]&&(gel[2]-before[0])*travel<=52)jump=i;
      const held=jump>=0&&i<jump+(mode==='tap'?1:mode==='short'?5:40);
      const axis=i<12||climb&&before[0]>=gel[2]?0:travel;
      v.runner_swim(held);
      v.runner_input(axis,i===jump,false,dir>0?w:0,before[1]+17,false,1);
      v.sense();v.step(0,0,false,false,0,0,0,0);await q.onSubmittedWorkDone();
      const r=v.runner_state(),g=v.gelatin_state();
      if(!r.length||!r.every(Number.isFinite)||v.failed()||v.substeps()>=v.substep_cap()||Math.max(v.body_speed(),v.vmax())>=35)throw Error(mode+' unsafe at '+i);
      const top=g.length?Math.max(...g.slice(8).filter((_,j)=>j%2)):0;
      rows.push([i,axis,+ (i===jump),+held,r[0],r[1],r[9],r[2],r[3],r[5],g[2]||0,top,v.robot_state().length/8].map(n=>+n.toFixed(4)));
      if((loop?[10,66,101,119,134,151,175,205,242]:[10,28,49,66,80,101,134,170]).includes(i)){
        v.present();
        const f=document.createElement('canvas');f.width=w;f.height=h;
        f.getContext('2d').drawImage(c,0,0);
        pics[i]=f.toDataURL();
      }
    }
    return {rows,pics};
  }finally{GPUQueue.prototype.submit=sub;v.free();}
}
