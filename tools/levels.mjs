import {spawnSync} from 'node:child_process';
import {writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {highlands} from '../public/game/highlands.js';
import {geology} from '../public/game/geology.js';
import {defaults,motion} from '../public/game/feel.js';
import {width,height} from '../public/game/world.js';

const count=Number(process.argv[2]||100),out=process.argv[3]||'target/seeds.json';
const rows=[];
for(let start=0;start<count;start+=16){
  const chunks=[];
  for(let i=start;i<Math.min(count,start+16);i++){
    const key=(487+i*2654435761)>>>0;
    const t=performance.now(),world=highlands(key),{spans,counts}=geology(world);
    const grid=Buffer.alloc(width*height),meta=Buffer.alloc(46);
    world.pits.forEach((p,j)=>meta.writeUInt16LE(p.x,2*j));
    Buffer.from(motion(defaults).buffer).copy(meta,14);
    for(const [name,x,y,end,top] of spans){
      for(let v=y;v<top;v++)grid.fill(1,v*width+x,v*width+end);
      assert(!['water','lava','sand'].includes(name));
    }
    if(process.argv.includes('--damage')){
      for(const s of world.beds)if(s.step){
        for(let y=s.top-6;y<s.top;y++)grid.fill(0,y*width+s.x,y*width+s.end);
      }
    }
    rows.push({key,ms:+(performance.now()-t).toFixed(2),counts,depths:world.pits.map(p=>p.depth)});
    chunks.push(meta,grid);
  }
  const p=spawnSync('target/release/examples/route',{input:Buffer.concat(chunks)});
  if(p.error)throw p.error;
  if(p.status)throw Error(String(p.stderr));
  const text=p.stdout.toString().trim().split('\n');
  assert.equal(text.length,chunks.length/2);
  text.forEach((s,i)=>{
    const [passed,rooms,jumps,ticks,length,x,y,hp]=s.split(' ').map(Number);
    Object.assign(rows[start+i],{passed,rooms,jumps,ticks,length,x,y,hp});
  });
}
writeFileSync(out,JSON.stringify(rows)+'\n');
const failed=rows.filter(r=>r.passed!==12||r.rooms!==511||!r.hp);
console.log(count,failed.length,failed.slice(0,6).map(r=>[r.key,r.passed,r.x,r.y]));
for(const k of ['ticks','jumps','length','ms']){
  const a=rows.map(r=>r[k]).sort((a,b)=>a-b);
  console.log(k,a[0],a[Math.floor(.5*count)],a[Math.floor(.95*count)],a.at(-1));
}
assert.equal(failed.length,0);
