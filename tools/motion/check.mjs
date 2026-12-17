import {readFileSync} from 'node:fs';
import {analyse,comfort} from './metrics.mjs';
const [version='after',root='docs/receipts/GAME-5/runs']=process.argv.slice(2);
const read=k=>JSON.parse(readFileSync(root+'/'+version+'-'+k+'.json'));
const reference=read('high-60'),ticks=new Map(reference.frames.map(f=>[f.step,f]));
const state=f=>JSON.stringify([f.tick,f.particles,f.meanV2,f.speed,f.entities.map(e=>[e.id,e.sim])]);
const anchor=new Map(reference.frames.map(f=>[Math.round(f.time*100),f]));
const fails=[];
for(const q of ['high','low'])for(const hz of ['144','60','30','uneven']){
  const id=q+'-'+hz,d=read(id),rows=d.frames.filter(f=>f.step>=5);
  const metrics=[...analyse(d),...comfort(d)];
  const bad=metrics.filter(m=>!m.pass||m.stops||m.reversals);
  const drift=rows.filter(f=>ticks.has(f.step)&&state(f)!==state(ticks.get(f.step)));
  const errors=[];
  for(const f of rows){
    const b=anchor.get(Math.round(f.time*100));
    if(!b)continue;
    const at=r=>[...r.entities[0].screen,...r.transform,...Object.values(r.layers).flat()];
    const p=at(b);errors.push(Math.max(...at(f).map((v,i)=>Math.abs(v-p[i]))));
  }
  const e=Math.max(...errors);
  console.log(id,'tick mismatches',drift.length,'shared paints',errors.length,'max px',+e.toFixed(3),
    'comfort',metrics.slice(-3).map(m=>m.value),'failed',bad.map(m=>m.name).join(', '));
  if(bad.length||drift.length||e>.05||errors.length<40||rows.at(-1).step<640||
    !rows.some(f=>f.phase==='gravel'&&f.particles>=28)||!rows.some(f=>f.phase==='water'&&f.particles>=500)||
    !rows.some(f=>f.phase==='grenade'&&f.entities.length>3)||!rows.some(f=>f.phase==='fall'&&f.entities[0].sim[1]<70))fails.push(id);
}
const failed=fails.length>0;
if(process.argv.includes('--expect-baseline')){
  if(version!=='before'||fails.length!==8)throw Error('Original judder no longer reproduced');
}else if(failed)throw Error('Motion failed '+fails.join(', '));
