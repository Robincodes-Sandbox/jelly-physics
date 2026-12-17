import {chromium} from 'playwright';
import {writeFile,mkdir} from 'node:fs/promises';
import assert from 'node:assert/strict';

const [name,base='http://127.0.0.1:8796/b/feat-game-engine/game/',out='target/gameplay']=process.argv.slice(2);
const test=await import('./meadow/'+name+'.mjs');
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist',...(process.platform==='darwin'?['--use-angle=metal']:[])]});
const p=await b.newPage({viewport:{width:1280,height:720}});
const errors=[];
p.on('pageerror',e=>errors.push(e.message));
p.on('console',m=>{if(m.type()==='error'||/While validating|\[Invalid /.test(m.text()))errors.push(m.text())});
try{
  await mkdir(out,{recursive:true});
  await p.goto(new URL('world.js',base).href);
  await p.evaluate(async()=>{
    const {connect}=await import('./engine.js');
    const {anchor}=await import('./terrain.js');
    const {width,height,seed}=await import('./world.js');
    const {caverns}=await import('./caverns.js');
    const pause=()=>new Promise(requestAnimationFrame);
    const canvas=()=>Object.assign(document.createElement('canvas'),{width,height});
    window.lab=async(world=caverns(seed),options={})=>{
      const e=await connect(canvas(),canvas(),world.key,options);
      const survey=anchor(world,e);
      e.spawn(world.spawn);
      const tick=(keys={})=>{
        const a=e.advance(1,{axis:0,jump:false,swim:false,duck:false,aim:[215,73],fire:false,slot:1,...keys});
        const [v,n,max]=e.limits();
        if(!Number.isFinite(a[0]+a[1]+v)||v>=40||n>=max)throw Error('Unsafe tick '+[e.read().tick,v,n,max]);
        return a;
      };
      return {world,e,survey,tick,pause};
    };
  });
  const result=test.browser?await test.browser(p,base,out):await p.evaluate(test.record);
  await writeFile(out+'/'+name+'.json',JSON.stringify(result)+'\n');
  assert.deepEqual(errors,[]);
  test.check(result,assert);
}finally{await b.close()}
