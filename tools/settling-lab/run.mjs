// node tools/settling-lab/run.mjs [sand water lava collapse explosion]
import {chromium} from 'playwright';
import {existsSync} from 'node:fs';
import {readFile,writeFile,mkdir} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {createHash} from 'node:crypto';
import assert from 'node:assert/strict';
import {judge} from './judge.mjs';

const root=fileURLToPath(new URL('../../',import.meta.url));
const dest=process.env.SETTLING_OUT||root+'docs/receipts/GAME-5/settling';
const archives=['collapse-before.json','lava-before.json'];
const all=['sand','water','lava','collapse','explosion'];
const cases=process.argv.length>2?process.argv.slice(2):all;
assert(cases.every(c=>all.includes(c)));
const gpu=process.env.SETTLING_GPU?process.env.SETTLING_GPU+'/':root+'public/viewer/gpu/';
const wasm='jp_webgpu_bg.wasm';
const assets=new Map();
for(const [file,name] of [[gpu+wasm,wasm],[gpu+'jp_webgpu.js','jp_webgpu.js'],
  [root+'tools/settling-lab/scene.mjs','scene.mjs'],[root+'tools/settling-lab/stats.mjs','stats.mjs']])
  assets.set('/'+name,await readFile(file));
const sha256=createHash('sha256').update(assets.get('/'+wasm)).digest('hex');
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu',
  '--ignore-gpu-blocklist',...(process.platform==='darwin'?['--use-angle=metal']:[])]});
try{
  await mkdir(dest,{recursive:true});
  const failed=[];
  for(const key of cases){
    const page=await browser.newPage();
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    page.on('console',m=>{if(m.type()==='error'||/While validating|device lost/.test(m.text()))errors.push(m.text())});
    // Serve this worktree's actual viewer binaries, without depending on another checkout's dev server.
    await page.route('http://127.0.0.1/**',route=>{
      const p=new URL(route.request().url()).pathname;
      if(p==='/')return route.fulfill({contentType:'text/html',body:'<canvas></canvas>'});
      if(!assets.has(p))return route.abort();
      return route.fulfill({contentType:p.endsWith('.wasm')?'application/wasm':'text/javascript',body:assets.get(p)});
    });
    await page.goto('http://127.0.0.1/');
    const record=async draw=>page.evaluate(async({key,draw})=>(await import('./scene.mjs')).run(key,draw),{key,draw});
    const first=await record(true);
    const replay=await record(false);
    await page.close();
    assert.deepEqual(errors,[]);
    assert.equal(first.frames.length,replay.frames.length);
    first.frames.forEach((f,i)=>{
      f.replayHash=replay.frames[i].hash;
      f.different=Number(f.hash!==f.replayHash);
    });
    const data=judge({...first,sha256});
    await mkdir(dest+'/'+key,{recursive:true});
    for(const row of data.frames){
      const bytes=Buffer.from(row.image.split(',')[1],'base64');
      assert(bytes.length>100);
      row.image=key+'/'+row.tick+'.png';
      await writeFile(dest+'/'+row.image,bytes);
    }
    console.log(key,data.metrics);
    await writeFile(dest+'/'+key+'.json',JSON.stringify(data)+'\n');
    for(const m of data.metrics)if(!m.pass)failed.push({key,...m});
  }
  if(cases===all){
    const index=all.map(key=>key+'.json');
    for(const archive of archives)if(existsSync(dest+'/'+archive))index.push(archive);
    await writeFile(dest+'/index.json',JSON.stringify(index)+'\n');
  }
  if(failed.length){console.error('WRONG',failed);process.exitCode=1}
}finally{await browser.close()}
