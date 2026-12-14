// Read samples from the two identical seven-ring replays.
import assert from 'node:assert/strict';
import {readFileSync,writeFileSync} from 'node:fs';

const [source,tag]=process.argv.slice(2);
const raw=readFileSync(source,'utf8'),lines=raw.split('\n');
const take=key=>JSON.parse(lines.find(s=>s.startsWith(key+' ')).slice(key.length+1));
const proof=source.endsWith('.json')?JSON.parse(raw):{trace:take('ledge'),end:take('many'),streaks:take('shelf highlights')};
const {trace,end,streaks}=proof;
if(tag)writeFileSync('docs/controls/data/'+tag+'-packing.json',JSON.stringify(proof,null,2)+'\n');
assert.equal(trace.length,7);
assert.ok(trace.every(s=>s.water===60940));
assert.equal(end.tick,505);
assert.equal(end.ruptured,0);
assert.ok(end.peakMps<12&&end.p99Mps<.5);
const checks={
  shelf:trace.slice(1).every(s=>s.ledge.max<=8),
  settled:end.densest<=16&&end.crowded<=32,
  streaks:streaks<12,
};
console.log(tag??source,checks,{max:end.ledge.max,peak:end.densest,crowded:end.crowded,streaks});
if(!Object.values(checks).every(Boolean))process.exitCode=1;
