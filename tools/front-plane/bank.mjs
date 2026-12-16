// Match the archived alpha planes to a replay carrying native particle centres.
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {PNG} from 'playwright-core/lib/utilsBundle';
import assert from 'node:assert/strict';
const root='docs/receipts/TEST-W3/',out=root+'bank/';
mkdirSync(out,{recursive:true});
const key='flow-30-vessel--1-2',read=f=>JSON.parse(readFileSync(f));
const results={},images=[];
const [before,after,oldMatrix,newMatrix,oldFlow,newFlow]=process.argv.slice(2);
let points;
for(const [s,path,matrix] of [['before',before,oldMatrix],['after',after,newMatrix]]){
  const replay=read(path+'/'+key+'.json'),shots=root+'sources/'+s+'-'+key+'-22';
  const archived=PNG.sync.read(readFileSync(shots+'.png'));
  const actual=PNG.sync.read(readFileSync(path+'/'+key+'-22.png'));
  const {centres,tick,bandsAtGate,count,past}=replay.frames[22];
  assert.equal(tick,139);assert.equal(centres.length,2640);
  centres.sort(([x,y,m],[u,v,k])=>x-u||y-v||m-k);
  if(points)assert.deepEqual(points,centres);
  points=centres;
  let rgb=0;
  for(let i=3;i<actual.data.length;i+=4){
    assert.equal(archived.data[i],actual.data[i]);
    if(!archived.data.subarray(i-3,i).equals(actual.data.subarray(i-3,i)))rgb++;
  }
  images.push(archived);
  const v=read(matrix+'/verdicts.json');
  assert.deepEqual(v.hashes,[replay.sha]);
  let frames=0,particles=0,uncovered=0;
  for(const {key:k,c} of v.result){
    if(c.kind!=='flow')continue;
    for(const r of read(matrix+'/'+k+'.json').frames){
      frames++;
      if(r.bandsAtGate.some(b=>b.visible!==b.n))uncovered++;
      particles+=r.bandsAtGate.reduce((n,b)=>n+b.n-b.visible,0);
    }
  }
  assert.equal(frames,5904);
  const dir=s==='before'?oldFlow:newFlow;
  const full=read(dir+'/verdicts.json');
  assert.deepEqual(full.hashes,v.hashes);
  const selected=v.result.filter(r=>r.c.kind==='flow').map(r=>r.key).sort();
  assert.deepEqual(full.result.map(r=>r.key).sort(),selected);
  let blank=0,thin=0,checked=0;
  for(const k of selected){
    const run=read(dir+'/'+k+'.json');
    assert.equal(run.sha,replay.sha);
    assert.equal(run.frames.length,36);
    for(const r of run.frames){
      checked++;
      assert(r.bandsAtGate.every(b=>Number.isInteger(b.blank)));
      if(r.bandsAtGate.some(b=>b.blank))blank++;
      if(r.bandsAtGate.some(b=>b.visible!==b.n))thin++;
    }
  }
  assert.equal(checked,frames);
  results[s]={sha:replay.sha,tick,count,past,bandsAtGate,rgb,flow:{frames,uncovered,particles,blank,thin}};
}
const [a,b]=images,w=a.width,h=a.height;
const hits=new Uint32Array(w*h);
for(const [x,y] of points)hits[x+y*w]++;
const lost=i=>a.data[4*i+3]>0&&b.data[4*i+3]===0;
const zones={left:[100,174,169,223],reported:[190,174,350,223],underLip:[125,206,169,223],frame:[0,0,w-1,h-1]};
for(const [k,box] of Object.entries(zones)){
  const [x0,y0,x1,y1]=box;
  let n=0,hidden=0,removed=0,removedCentres=0;
  for(let y=y0;y<=y1;y++)for(let x=x0;x<=x1;x++){
    const i=x+w*y;
    n+=hits[i];
    if(!b.data[4*i+3])hidden+=hits[i];
    if(lost(i)){removed++;removedCentres+=hits[i]}
  }
  results[k]={box,n,hidden,removed,removedCentres};
}
assert.equal(results.frame.removedCentres,0);
assert.equal(results.frame.hidden,0);
assert.equal(results.underLip.n,0);
assert(results.underLip.removed>0);
const map=new PNG({width:w,height:h});
for(let i=0;i<w*h;i++){
  const c=hits[i]?[71,230,203]:lost(i)?[252,89,148]:b.data[4*i+3]?[64,73,85]:[13,19,27];
  map.data.set([...c,255],4*i);
}
writeFileSync(out+'centres.png',PNG.sync.write(map));
writeFileSync(out+'samples.json',JSON.stringify({results,points})+'\n');
console.log(results);
