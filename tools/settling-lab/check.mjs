// Recompute from committed samples and check every referenced image.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {judge} from './judge.mjs';
const dest=process.env.SETTLING_OUT||fileURLToPath(new URL('../../docs/receipts/GAME-5/settling',import.meta.url));
const json=async path=>JSON.parse(await readFile(dest+'/'+path));
const list=await json('index.json');
const archives=['collapse-before.json','lava-before.json'];
assert.deepEqual(list.filter(k=>!archives.includes(k)),['sand.json','water.json','lava.json','collapse.json','explosion.json']);
let total=0,failed=0;
for(const file of list){
  const data=await json(file);
  const {frames,width,height,hz,fps,key}=data;
  const archived=archives.includes(file);
  assert.equal(file,key+(archived?'-before':'')+'.json');
  assert.equal(data.version,1);
  assert.equal(data.sha256.length,64);
  const rebuilt=judge(structuredClone(data));
  assert.deepEqual(data,rebuilt,'Chart or check does not match samples');
  assert(frames.length>=fps*8);
  for(const [i,a] of frames.entries()){
    if(!archived&&(key==='sand'||key==='collapse')&&a.angle!=null){
      assert(Math.abs(a.angle-(a.left+a.right)/2)<1e-6);
      assert(Number.isFinite(a.anglePeakSplit));
    }
    assert.equal(a.steps,hz/fps);
    assert.equal(a.tick,(i+1)*a.steps);
    assert.equal(a.time,+(1000*a.tick/hz).toFixed(4));
    assert(a.hash.startsWith(a.tick+' '+a.n+' '));
    assert.equal(a.different,Number(a.hash!==a.replayHash));
    assert.equal(a.image,file.slice(0,-5)+'/'+a.tick+'.png');
    assert(a.flow.every(v=>v.length===4&&v.every(Number.isFinite)&&v[0]>=0&&v[0]<width&&v[1]>=0&&v[1]<=height));
    assert(a.asleep>=0&&a.asleep<=100&&a.mass>0);
    assert(Math.abs(2*a.kinetic/a.mass-a.rms**2)<1e-6);
    const png=await readFile(dest+'/'+a.image);
    assert.equal(png.subarray(1,4).toString(),'PNG');
    assert.equal(png.readUInt32BE(16),width);
    assert.equal(png.readUInt32BE(20),height);
    assert.equal(png[25],6,'Expected RGBA');
  }
  assert(frames.some(a=>a.flow.length>0)&&frames.some(a=>a.shimmer>0));
  assert.equal(frames.filter(a=>a.different).length,0,'Physics changed on replay');
  const wrong=data.metrics.filter(m=>!m.pass);
  total+=frames.length;
  if(!archived)failed+=wrong.length;
  if(key==='lava'){
    const shut=frames.find(a=>a.tick===data.end);
    assert.equal(shut.emitted,90);
    assert.equal(shut.requests,90);
    assert(frames.filter(a=>a.tick>=data.end).every(a=>a.n===shut.n));
    if(archived)assert(wrong.some(m=>m.name==='Last second strip drift (px)'));
  }
  if(key==='collapse'){
    const [{previous,tick,count,overlap}]=data.events;
    assert.deepEqual([previous,tick,count,overlap],[59,60,704,0]);
    assert.equal(frames.find(a=>a.tick===tick).n,archived?701:704);
    if(!archived)assert(frames.every(a=>a.n===count));
  }
  console.log(file,frames.length,wrong.length?'WRONG '+wrong.map(a=>a.name).join(', '):'Pass');
}
console.log(total+' captures and paired hashes verified. '+failed+' physical checks failed.');
if(failed&&process.argv.includes('--strict'))process.exitCode=1;
