// Publish the frozen W3 review. Keep all observations including failed probes.
import {mkdirSync,readFileSync,writeFileSync,copyFileSync} from 'node:fs';
import {execFileSync} from 'node:child_process';
import {gunzipSync} from 'node:zlib';
import assert from 'node:assert/strict';

const [dir,old,fresh,oldLake,repeat,...extended]=process.argv.slice(2);
const dest='docs/receipts/TEST-W3';
const read=p=>JSON.parse(readFileSync(p+'.json'));
const save=(path,o,pretty=false)=>writeFileSync(path+'.json',JSON.stringify(o,null,pretty?2:0)+'\n');
mkdirSync(dest,{recursive:true});
mkdirSync('setups',{recursive:true});
const {items,cases,rules}=read(dir+'/plan');
const {hashes,runs,failed,missing,groups,result}=read(dir+'/verdicts');
assert.equal(runs,cases.length*2+12);
assert.equal(hashes.length,1);
assert.deepEqual(missing,[]);
const status={},saved={},tickets={},lakes=[];
const add=(id,r,rule)=>{
  const rows=tickets[id]??={};
  (rows[r.key]??={})[rule]=r.tests[rule];
};
function issue(k,r){
  switch(k){
    case 'surface':case 'thickness':
      return ['edge','ceiling'].includes(r.c.shape)?465:r.c.shape==='chamber'?466:474;
    case 'flux':case 'residence':return 467;
    case 'motion':return r.stats.missing?464:472;
    case 'mass':return 468;
    case 'phase':return 469;
    case 'performance':return 470;
    case 'colour':return 471;
    default:throw Error('Triage '+r.key+' '+k);
  }
}
for(const r of result){
  r.issues=[];
  for(const [k,details]of Object.entries(r.tests))if(details.length){
    const id=issue(k,r);
    if(!r.issues.includes(id))r.issues.push(id);
    add(id,r,k);
    saved[r.key]={c:r.c,d:r.d};
  }
}
assert.equal(Object.keys(saved).length,failed);

save(dest+'/results',result);
for(const [id,data]of Object.entries(tickets))save(dest+'/issue-'+id,data,true);
for(const [id,scenario,metric,threshold]of rules){
  const rows=result.filter(r=>id in r.tests),fails=rows.filter(r=>r.tests[id].length);
  status[id]=fails.length?'FAIL':'PASS';
  save(dest+'/'+id,{id,scenario,metric,threshold,status:status[id],tested:rows.length,
    failures:Object.fromEntries(fails.map(r=>[r.key,r.tests[id]])),checked:rows.map(r=>r.key)},true);
}
for(const [m,item]of Object.entries(items)){
  const id='id-'+item.id;
  const rows=result.filter(({c})=>c.m===m||c.upper===m||c.layers?.includes(m));
  assert(rows.length);
  status[id]=rows.some(r=>r.issues.length)?'FAIL':'PASS';
  save(dest+'/'+id,{item,status:status[id],checked:Object.fromEntries(rows.map(r=>[r.key,r.issues]))},true);
}


let samples=0;
for(const d of [1,2]){
  const name='/ticks-'+d+'.json.gz';
  const raw=JSON.parse(gunzipSync(readFileSync(dir+name)));
  assert.equal(raw.length,cases.length);
  for(const r of raw){
    assert.equal(r.sha,hashes[0]);
    samples+=r.frames.length+(r.control?.length??0);
    if(r.c.kind==='lake')lakes.push(r);
  }
  copyFileSync(dir+name,dest+name);
}
for(const path of extended){
  const runs=read(path+'/verdicts');
  assert.deepEqual(runs.hashes,hashes);
  for(const r of runs.result){
    const full=read(path+'/'+r.key);
    assert.equal(full.frames.at(-1).t,1200);
    lakes.push({...full,extended:true,tests:r.tests});
    if(Object.values(r.tests).some(a=>a.length)){
      const key=r.key+'-extended';
      saved[key]={c:r.c,d:r.d};
      (tickets[475]??={})[key]=r.tests;
    }
  }
}
for(const [key,{c}]of Object.entries(saved))if(key.endsWith('-extended')){
  for(const name of ['lake',...new Set([c.m,...c.layers].map(m=>'id-'+items[m].id))]){
    const data=read(dest+'/'+name);
    data.extended??={};
    data.extended[key]=tickets[475][key];
    data.status=status[name]='FAIL';
    save(dest+'/'+name,data,true);
  }
}
save(dir+'/status',status);
execFileSync('python3.12',['tools/front-plane/plan.py','checklist',dir+'/status.json']);
save('setups/TEST-W3',saved);
if(tickets[475])save(dest+'/issue-475',tickets[475],true);
save(dest+'/lakes',lakes);
const extra=read(repeat+'/verdicts').result[0];
assert.equal(extra.stats.frames,241);
save(dest+'/oil-repeat',read(repeat+'/'+extra.key));
const fixes=[
 [463,'Lava · 48 px · 5 s','lake-07-chamber-0-water-300-1',300,'Lower edge y, floor at 4 px','b1ba54a1'],
 [463,'Oil · 48 px · 5 s','lake-05-chamber-0-water-300-1',300,'Depth / height, surface at 1','b1ba54a1'],
 [463,'Honey · 48 px · 5 s','lake-15-chamber-0-water-300-1',300,'Lower edge y, floor at 4 px','b1ba54a1'],
 [459,'Sand over player','bank-03-runner-1',3,'Holes / exposed','a117e9ea + 7a156848'],
 [460,'Oil over water','layer-02-ring-oil-2',3,'Holes / exposed','a117e9ea'],
 [461,'Creamed corn','bank-41-ring-2',3,'Holes / exposed','7a156848'],
 [461,'Baked beans','bank-30-ring-1',3,'Holes / exposed','7a156848'],
 [462,'Reset after smoke','reset-02-none-1',0,'Stale air pixels','96d84f11']
];
const gallery=fixes.map(([id,title,key,t,measure,commit])=>{
  const pair=(id===463?[oldLake,dir]:[old,fresh]).map((src,i)=>{
    const r=read(src+'/'+key);
    if(i)assert.equal(r.sha,hashes[0]);
    else assert(r.sha.startsWith('ec4a7a88'));
    const shot=key+'-'+t+'.png',name=(i?'after-':'before-')+shot;
    copyFileSync(src+'/'+shot,dest+'/'+name);
    const f=r.frames.find(f=>f.t===t);
    const value=id===463?(r.c.m==='oil'?f.cube.immersion:f.cube.bottom):id===462?f.sky:f.holes+' / '+f.exposed;
    return {name,value,run:r};
  });
  save(dest+'/pair-'+key,pair.map(p=>p.run));
  return {id,title,key,t,measure,commit,pair:pair.map(({name,value})=>({name,value}))};
});
const findings={
  464:'A moving gap can have two opaque shoulders. Distinguish real open wakes from missing coverage before extending the overlay. W2 wade HIGH showed three clear samples once and zero on repeat.',
  465:'One-sided edge runs and the ceiling stop defeat the two-bank rule. Need a test for occupied support without painting across terrain.',
  466:'A lowered honey bank exposes the membrane interior. At LOW the first failing frame has 422 clear pixels. Check the moving mask against the crest.',
  467:'Partial obstructions reduce pulse gain or stop transit. Cohesive material can jam. Separate physical blockage from the visible flow before changing forces.',
  468:'Evaporation, reaction, debris and the air field lack a closed per-ID mass ledger. A count change here cannot establish actual loss.',
  469:'Onset or product lists differ. Rock fragments contribute gravel and obscure reaction-only comparisons. Steam visibility differs too.',
  470:'Paired median exceeds 120% of open. Short samples include queue delay and concurrent jobs. Isolate the flagged timings on idle hardware.',
  471:'One baked beans sample exceeds the RGB limit. Verify whether the local patch contains a piece before altering the palette.',
  472:'Sand crawl travelled 0.956 px in the observation window. Check traction over a longer interval.',
  473:'The water, jelly and oil drop retains motion after 20 s. The mechanical subtotal falls while kinetic energy rebounds. Measure strain exchange before assigning a leak.',
  475:'The 96 px oil cube rises between 5 and 20 s. Measured energy rebounds 741 J or 1.43% of initial. The last 100 ticks alone miss this. A repeat peaked at 1.58% at tick 870 and ended at 0.60%. Check displaced water and stored work.',
  474:'Four wet samples above the LOW touching rim. Check subpixel coverage on saved and nested rings.'
};
const report={
  verdict:'WRONG',date:'2026-12-16',branch:'controls',base:'203be9a3',viewer:'44b2b665',suite:'2ddecbd4',hashes,
  recipes:cases.length,materials:Object.keys(items).length,runs,samples,failed,missing,groups,
  nonTiming:result.filter(r=>r.issues.some(n=>n!==470)).length,
  zeroOpen:result.filter(r=>r.stats.open===0).map(r=>r.key),
  extended:lakes.filter(r=>r.extended).map(r=>({key:r.c.key,d:r.d,tests:r.tests})),
  repeat:{...extra.stats,series:'oil-repeat.json'},
  findings,gallery,rules,counts:Object.fromEntries(Object.entries(tickets).map(([id,rows])=>[id,Object.keys(rows).length])),
  replay:'ARCHIVE=1 node tools/front-plane/run.mjs',
  evidence:'TEST-W3/index.html, results.json, ticks-{1,2}.json.gz, lakes.json, issue-N.json, pair-KEY.json. Replay failures from setups/TEST-W3.json.',
  preview:'http://127.0.0.1:8796/b/controls/w3/',
  gates:{native:'490 passed, 7 ignored. Format and both clippy targets green.',
    browser:'Viewer, upload, workshop motion, depth visual, close plane, gelatin, chamber flow, chamber level green. Volume 30/30 on repeat. First wade HIGH had three through samples.',
    routes:'12/12. Initial simple LOW startup exceeded 12 seconds under concurrent jobs. Retest allowed 30 seconds for startup.'},
  limits:[
    'The CPU fallback advances the 2D oracle without the single-plane overlay or sealed chamber. Three flats use their own renderer. Route checks cover operation, not pixel parity.',
    'Held alpha and RGB compare against the dry silhouette. A moving hole between full shoulders flags investigation. It can be a real opening.',
    'Liquid and grain inventory includes held units. Prescribed edit ticks allow replacement. Gas and reaction mass are unresolved. The steam compatibility ID and the live gas field are separate. Foam is inert in this catalogue.',
    'Lakes sample every five ticks and guard each step. Chamber mesh velocity uses consecutive boundary positions with equal nodal weights. Kinetic plus gravitational energy excludes heat, elastic strain and internal waves. A lateral head adds external energy at tick 100.',
    'Each density represents a different slice thickness. Compare energies within one density. Late gain is the final 100 ticks divided by initial energy. Centre transport integrates signed mean horizontal velocity for ticks 100 to 195, in metres.',
    'Performance flags include short and concurrent samples. Timing and GPU schedules vary between replays. Six open oobleck pulses did not cross, so a gain ratio is unavailable.'
  ]
};
save(dest,report,true);
copyFileSync(dest+'.json',dest+'/summary.json');
copyFileSync('tools/front-plane/report.html',dest+'/index.html');
console.log(runs,failed,report.nonTiming,report.counts,report.extended.length);
