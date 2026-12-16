// ADR 0163. Use the same origin as Runner::origin, before camera scaling.
import assert from 'node:assert/strict';
import {readFileSync, writeFileSync, mkdirSync} from 'node:fs';

function measure(y){
  const delta=y.slice(1).map((p,i)=>p-y[i]);
  const peaks=[],troughs=[],seconds=Array(10).fill(0);
  let streak=0,longest=0;
  for(let i=1;i<delta.length;i++){
    const a=delta[i-1],b=delta[i];
    if(a>0&&b<0){peaks.push(i); seconds[Math.floor(i/60)]++}
    if(a<0&&b>0)troughs.push(i);
    streak=a*b<0?streak+1:0;
    longest=Math.max(longest,streak);
  }
  // Count all pairs, including fractional changes and the exact second boundaries.
  return {peaks,troughs,seconds,perSecond:peaks.length/10,longest};
}

function analyse(data){
  const {d,rows,summary}=data;
  assert.equal(rows.length,601);
  assert(rows.every((r,i)=>r[0]===rows[0][0]+i&&Number.isFinite(r[2])));
  const y=rows.map(r=>r[2]);
  const body=measure(y),sprite=measure(y.map(v=>Math.round(v*d)));
  const delta=y.slice(1).map((p,i)=>p-y[i]);
  for(const trace of [body,sprite]){
    trace.planted=trace.peaks.filter(i=>rows[i-1][6]&&rows[i][6]&&rows[i+1][6]);
  }
  // Classify motion at the design speed independently from the reversal count.
  const atSpeed=delta.flatMap((v,i)=>Math.abs(Math.abs(v)-57/60)<0.0001?[i]:[]);
  const grade=atSpeed.filter(i=>delta[i-1]*delta[i]>0||delta[i+1]*delta[i]>0);
  return {body,sprite,atSpeed:atSpeed.length,onGrade:grade.length,summary};
}

const [prev,next,output]=process.argv.slice(2);
const report={};
mkdirSync(output,{recursive:true});
for(const bed of ['rock','sand','fresh'])for(const d of [1,2]){
  const key=bed+'-'+d;
  const read=path=>JSON.parse(readFileSync(path));
  const trials=bed==='fresh'?3:1;
  const pair={before:[],after:[]};
  for(let i=0;i<trials;i++){
    for(const [stage,folder] of [['before',prev],['after',next]]){
      const src=folder+(i?('rep'+i):'')+'/'+key+'.json';
      const run=read(src);
      assert.equal(run.d,d);assert.equal(run.surface,bed);
      const m=analyse(run);
      assert.equal(m.summary.over,0);
      assert(m.summary.travel>=750&&m.summary.turns>=3&&m.summary.ground>=450);
      if(bed==='fresh')assert(m.summary.rise>=6);
      m.file=stage+'-'+key+'-'+i+'.json';
      writeFileSync(output+'/'+m.file,JSON.stringify(run)+'\n');
      pair[stage].push(m);
    }
  }
  report[key]=pair;
  for(const [stage,runs] of Object.entries(pair)){
    const count=k=>runs.reduce((n,r)=>n+r[k].peaks.length,0);
    console.log(key,stage,count('body'),count('sprite'),runs.map(r=>r.summary.p95));
  }
}
writeFileSync(output+'/pairs.json',JSON.stringify(report,null,2)+'\n');
for(const d of [1,2]){
  const {before,after}=report['fresh-'+d];
  for(const k of ['body','sprite']){
    const sum=runs=>runs.reduce((n,r)=>n+r[k].peaks.length,0);
    assert(sum(after)<sum(before),k+' up-down pairs at density '+d);
    assert(after.every(r=>!r[k].planted.length),k+' bob under continuous support at density '+d);
  }
}
