// node tools/front-plane/run.mjs [base URL] [output] [case regex]
import {chromium} from 'playwright';
import {readFileSync,writeFileSync,mkdirSync,existsSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {homedir} from 'node:os';
import {judge} from './judge.mjs';
import {viewers} from './viewer.mjs';
import {createHash} from 'node:crypto';
const args=process.argv.slice(2);
const replay=args[0]==='--replay'?args[1]:null;
const list=args[0]==='--list';
const [base=process.env.VIEWER_URL??'http://127.0.0.1:8796/',out='target/front-plane',match='.*']=replay?args.slice(2):args;
const plan=JSON.parse(execFileSync('python3.12',['tools/front-plane/plan.py','plan']));
if(list){console.log(plan.cases.map(c=>c.key).join('\n'));process.exit(0)}
const saved=replay&&existsSync('setups/TEST-W3.json')?JSON.parse(readFileSync('setups/TEST-W3.json'))[replay]:null;
let selected=saved?[saved.c]:plan.cases.filter(c=>replay?c.key===replay:new RegExp(match).test(c.key));
// Some GPU colour and contact seeds advance across resets. Replay the
// same page history when a standalone case differs from a full sweep.
if(process.env.PREFIX){
  if(!saved||saved.c.kind==='lake'||saved.c.contrast||process.env.STEAM_X)
    throw Error('PREFIX requires a saved standard non-lake setup');
  const last=plan.cases.findIndex(c=>c.key===saved.c.key);
  if(last<0)throw Error('Saved recipe is outside the current sweep');
  selected=plan.cases.slice(0,last+1).filter(c=>c.kind!=='lake');
}
const densities=saved?[saved.d]:process.env.DENSITY?[Number(process.env.DENSITY)]:[1,2];
if(!densities.every(d=>d===1||d===2))throw Error('DENSITY must be 1 or 2');
const contrast=process.env.CONTRAST;
if(contrast){
  if(!['terrain','workshop','clear'].includes(contrast))throw Error('CONTRAST must be terrain, workshop or clear');
  for(const c of selected){
    if(c.kind!=='flow'&&!(contrast!=='terrain'&&c.kind==='through'))throw Error('Select matching pulses');
    c.contrast=contrast;
  }
}
if(process.env.STEAM_X){
  const x=Number(process.env.STEAM_X);
  if(selected.length!==1||selected[0].key!=='change-46-ring'||!Number.isInteger(x)||x<12||x>180)
    throw Error('Select the steam ring and a source x between 12 and 180 play pixels');
  selected[0].sourceX=x;
}
const focus=process.env.TIMING_KEYS?new Set(Object.keys(JSON.parse(readFileSync(process.env.TIMING_KEYS)))):null;
if(focus&&(replay||contrast||match!=='.*'||densities.length!==2))throw Error('TIMING_KEYS needs both densities and no additional selection');
const routes=!focus&&!replay&&match==='.*'&&densities.length===2;
const fingerprint=createHash('sha256');
for(const f of ['scenes','lake','raster','probe','world','ledger','paths','markers'])fingerprint.update(readFileSync('tools/front-plane/'+f+'.mjs'));
const paths=process.env.PATH_GRID==='1';
const countMarkers=process.env.MARKERS==='1';
const inspect=process.env.INSPECT==='1';
const contacts=process.env.CONTACT_PAIR==='1';
if(contacts&&(!inspect||!countMarkers||!process.env.SHOTS))throw Error('CONTACT_PAIR requires INSPECT, MARKERS and SHOTS');
if(inspect&&(focus||selected.some(c=>c.kind==='lake')))throw Error('Use INSPECT with selected non-lake runs only');
fingerprint.update(JSON.stringify([plan.items,paths,inspect,countMarkers]));
const recipe=fingerprint.digest('hex');
if(!selected.length)throw Error('No matching cases');
if(process.env.LAKE_TICKS){
  const n=Number(process.env.LAKE_TICKS);
  if(!Number.isInteger(n)||n<300||n>3600||n%5||selected.some(c=>c.kind!=='lake'))throw Error('Select only lake runs and 300..3600 ticks in multiples of 5');
  for(const c of selected)c.length=n;
}
mkdirSync(out,{recursive:true});
writeFileSync(out+'/plan.json',JSON.stringify(plan));
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
try{
 for(const d of densities){
  for(const group of ['probe','lake']){
  const batch=selected.filter(c=>(c.kind==='lake')===(group==='lake')&&(!focus||focus.has(c.key+'-'+d)));
  if(!batch.length)continue;
  const page=await b.newPage({viewport:{width:160,height:250}}),errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error'||/device lost|While validating/i.test(m.text()))errors.push(m.text().slice(0,500))});
  const url=new URL('__front__/',base).href;
  await page.route(url+'**',r=>{
    const f=r.request().url().slice(url.length);
    if(!f)return r.fulfill({contentType:'text/html',body:'<style>body{margin:0}canvas{width:192px}</style><canvas></canvas>'});
    if(!['lake.mjs','probe.mjs','ledger.mjs','paths.mjs','verify.mjs','world.mjs','scenes.mjs','raster.mjs','markers.mjs'].includes(f))return r.abort();
    const path=f==='verify.mjs'?homedir()+'/Projects/.container/lib/components/Verifiable.js':'tools/front-plane/'+f;
    if(f==='verify.mjs'&&!existsSync(path))return r.fulfill({contentType:'text/javascript',body:'export default null'});
    return r.fulfill({contentType:'text/javascript',body:readFileSync(path)});
  });
  await page.goto(url);
  const wasm=page.waitForResponse(r=>r.url().endsWith('jp_webgpu_bg.wasm'));
  await page.evaluate(async o=>{const lib=await import('./'+o.group+'.mjs');await (lib.init??lib.lake)(o)},{base,d,items:plan.items,group,paths,inspect,countMarkers,contacts,meter:!focus,play:contrast==='workshop'?.0375:.015});
  const sha=createHash('sha256').update(await (await wasm).body()).digest('hex');
  for(const c of batch){
    const key=c.key+'-'+d,path=out+'/'+key+'.json';
    if(process.env.RESUME&&!process.env.PREFIX&&existsSync(path)){
      const old=JSON.parse(readFileSync(path));
      if(old.sha===sha&&old.recipe===recipe&&JSON.stringify(c)===JSON.stringify(old.c)&&old.frames?.length)continue;
    }
    const shots=process.env.PREFIX&&c.key!==saved.c.key?undefined:process.env.SHOTS?.split(',').map(Number);
    let run;
    try{run=await page.evaluate(([c,shots])=>window.runCase(c,shots),[c,shots]);}
    catch(e){
      console.error(key,e.message,errors);
      writeFileSync(path,JSON.stringify({c,d,sha,error:e.message,errors})+'\n');
      if(!/refused/.test(e.message))throw e;
      continue;
    }
    for(const [t,png]of Object.entries(run.shots))writeFileSync(out+'/'+key+'-'+t+'.png',Buffer.from(png.split(',')[1],'base64'));
    delete run.shots;
    run.sha=sha;run.recipe=recipe;
    writeFileSync(path,JSON.stringify(run)+'\n');
    if(errors.length)throw Error(errors.join('\n'));
    const a=run.frames.at(-1);
    console.log(key,a.count,...(group==='lake'?[a.cube?.y,a.cube?.immersion,a.speed,a.K]:[a.holes,a.exposed,a.seam,a.past,a.ms]));
  }
  await page.close();
  }
 }
 if(routes)await viewers(b,base,out);
}finally{await b.close()}
if(judge(out,plan,selected,densities,routes,!!process.env.ARCHIVE,focus)&&!process.env.RECORD)process.exitCode=1;
