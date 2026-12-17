// Offline assertions for the recordings served by stress/index.html.
import {readFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const out=process.argv[2]||'docs/receipts/GAME-5/stress';
let wasm;
for(const test of ['replay','load','idle']){
  const row=JSON.parse(await readFile(out+'/'+test+'.json','utf8'));
  wasm??=row.sha256;
  assert.equal(row.sha256,wasm);
  assert.equal(row.test,test);
  assert.deepEqual(row.errors,[]);
  const {check}=await import('./'+test+'.mjs');
  check(row,assert);
  console.log(test,'OK');
}
