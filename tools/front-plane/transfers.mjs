// node tools/front-plane/transfers.mjs target/<full-sweep>
import {readFileSync,writeFileSync,mkdirSync} from 'node:fs';
import {account} from './ledger.mjs';
import assert from 'node:assert/strict';

const src=process.argv[2],dest='docs/receipts/TEST-W3/transfers';
const read=k=>JSON.parse(readFileSync(src+'/'+k+'.json'));
const {items}=read('plan');
const cases={},totals={pairs:0,frames:0,airErrors:0,evaporationErrors:0,phaseErrors:0,massFlags:0};
for(const r of read('verdicts').result){
  if(!['change','contact'].includes(r.c.kind))continue;
  const {c,d,frames,control}=read(r.key);
  const both=[frames,control].map(a=>{
    const ledger=account(c,d,items,a);
    for(const row of ledger.samples){
      totals.frames++;
      if(row.air)totals.airErrors++;
      if(row.matter)totals.evaporationErrors++;
      if(row.faults.includes('phase balance'))totals.phaseErrors++;
      assert(Number.isSafeInteger(row.air)&&Number.isSafeInteger(row.matter));
    }
    return ledger;
  });
  totals.pairs++;
  if(r.tests.mass.length)totals.massFlags++;
  assert.equal(!!r.tests.mass.length,both.some(b=>b.samples.some(s=>s.faults.length)));
  cases[r.key]={material:c.m,phase:r.stats.phase,observed:r.stats.snapshotPhase,
    ok:!r.tests.phase.length,closed:!r.tests.mass.length,both};
}
assert.equal(totals.pairs,26);
mkdirSync(dest,{recursive:true});
for(const [name,obj] of Object.entries({totals,cases}))
  writeFileSync(dest+'/'+name+'.json',JSON.stringify(obj)+'\n');
console.log(totals);
