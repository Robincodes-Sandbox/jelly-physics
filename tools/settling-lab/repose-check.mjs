// #501. Verify archived top surfaces independently of renderer and simulation.
import assert from 'node:assert/strict';
import {readFile} from 'node:fs/promises';
import {repose} from './stats.mjs';

const dir=new URL('../../docs/receipts/GAME-5/settling/',import.meta.url);
const read=async k=>JSON.parse(await readFile(new URL(k+'.json',dir)));
const near=(a,b)=>assert(Math.abs(a-b)<1e-6,[a,b].join(' differs from '));
function pile(a,b){
  const slope=d=>Math.tan(d*Math.PI/180);
  return Array.from({length:121},(_,x)=>Math.max(0,Math.min(20,(x-4)*slope(a),(116-x)*slope(b))));
}
const h=pile(32,36),exact=repose(h);
near(exact.left,32);
near(exact.right,36);
near(exact.angle,34);
near(exact.anglePeakSplit,34);
h.fill(12,50,69);
const pitted=repose(h);
near(pitted.angle,34);
assert(pitted.anglePeakSplit<28);
near(repose(h.toReversed()).angle,34);
near(repose(pile(21,23)).angle,22);
assert.equal(repose(h.slice(0,43)).angle,undefined);
assert.equal(repose([0,1,2,3,0]).angle,undefined);
const {rows}=await read('repose');
assert.equal(rows.length,10);
const verify=r=>{
  assert.equal(r.h.length,160);
  const fit=repose(r.h);
  for(const k of ['angle','left','right','anglePeakSplit'])near(fit[k],r[k]);
};
for(const r of rows){
  verify(r);
  assert.equal(r.sleep,r.n);
  const inBand=r.angle>=28&&r.angle<=38;
  if(r.material==='sand')assert.equal(inBand,r.mode!=='rows',r.label);
  if(r.key==='ticket'||r.key==='collapse'){
    const data=await read(r.key==='ticket'?'sand':'collapse');
    const f=data.frames.at(-1);
    for(const k of ['tick','n','angle','anglePeakSplit','left','right'])assert.equal(r[k],f[k]);
    assert(r.anglePeakSplit<28);
  }
  console.log(r.label,r.anglePeakSplit,'→',r.angle,r.mode==='rows'?'WRONG #507':'');
}
const shifts=rows[0].shifted;
assert.equal(shifts.length,8);
for(const [i,r] of shifts.entries()){
  verify(r);
  near(r.offset,i/8);
  assert(r.anglePeakSplit<28&&r.angle>=28&&r.angle<=38);
}
if(process.argv.includes('--strict')&&rows.some(r=>r.material==='sand'&&(r.angle<28||r.angle>38)))process.exitCode=1;
