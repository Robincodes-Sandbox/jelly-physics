import {chromium} from 'playwright';
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {createHash} from 'node:crypto';
import {resolve} from 'node:path';
import assert from 'node:assert/strict';

const out=resolve(process.argv[3]||'target/stress');
const test=process.argv[2]||'idle';
const {record,check}=await import('./'+test+'.mjs');
await mkdir(out,{recursive:true});
const engine='public/viewer/gpu/jp_webgpu';
const wasm=await readFile(engine+'_bg.wasm');
const js=await readFile(engine+'.js');
const files=new Map([['/',['text/html','<canvas></canvas>']],['/jp_webgpu.js',['text/javascript',js]],['/jp_webgpu_bg.wasm',['application/wasm',wasm]]]);
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const page=await b.newPage();
const errors=[];
page.on('console',m=>{
  if(m.type()==='error'||/While validating|\[Invalid |device lost/i.test(m.text()))errors.push(m.text());
  if(m.type()==='log')console.log(m.text());
});
page.on('pageerror',e=>errors.push(e.message));
try{
  await page.route('http://127.0.0.1/**',r=>{
    const [contentType,body]=files.get(new URL(r.request().url()).pathname)||[];
    return body?r.fulfill({body,contentType}):r.abort();
  });
  await page.goto('http://127.0.0.1/');
  await page.evaluate(async()=>{
    const {default:init,GpuView}=await import('/jp_webgpu.js');
    await init();
    window.delay=ms=>new Promise(r=>setTimeout(r,ms));
    window.start=async(width,height,scale=.0375)=>{
      const canvas=Object.assign(document.createElement('canvas'),{width,height});
      const v=await GpuView.create_sandbox(canvas,width-8,height-4,scale,.0375,65536);
      v.game_world(width,height);
      const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
      const tick=async(n=1)=>{
        const from=performance.now();
        v.frame(n,0,0,false,false,0,0,0,0);
        await v.completed();
        const ms=performance.now()-from;
        if(v.failed()||!Number.isFinite(v.vmax())||v.vmax()>=40||v.substeps()>=v.substep_cap()||ms>2000)throw Error('Unsafe tick '+[v.ticks(),v.vmax(),v.substeps(),ms,v.failed()]);
        return ms;
      };
      const hash=async()=>{
        if(!v.request_print())throw Error('Copy busy');
        for(let i=0;i<100;i++){
          await delay(3);
          const h=v.take_print();
          if(h)return h;
        }
        throw Error('No GPU hash');
      };
      return {v,ids,tick,hash};
    };
    window.stats=values=>{
      const a=values.slice().sort((a,b)=>a-b);
      return [.5,.95,.99,1].map(q=>+a[Math.ceil(a.length*q)-1].toFixed(3));
    };
  });
  const run=await page.evaluate(record);
  const result={test,engine,sha256:createHash('sha256').update(wasm).digest('hex'),browser:b.version(),errors,...run};
  await writeFile(out+'/'+test+'.json',JSON.stringify(result)+'\n');
  assert.deepEqual(errors,[]);
  check(result,assert);
}finally{await b.close()}
