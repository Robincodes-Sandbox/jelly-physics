// Exercise pointer lead with the measured travel input and with a stationary
// actor. Change pointer direction six times per second.
import {readFileSync,writeFileSync} from 'node:fs';
import {camera} from '../../public/game/camera.js';
import {comfort} from './metrics.mjs';
import assert from 'node:assert/strict';

let reduced;
globalThis.matchMedia=()=>({matches:reduced});
globalThis.ResizeObserver=class {observe(){}};
const input=JSON.parse(readFileSync((process.argv[3]||'docs/receipts/GAME-5/runs')+'/after-high-60.json')).frames;
const all=[],sweep=process.argv.includes('--sweep');
const sizes=sweep?Array.from({length:84},(_,i)=>[390,390/(.95+i*.01)]):
  [[390,409.5],[390,390],[768,614.4],[390,273],[390,240],[1024,576]];
for(reduced of [false,true])for(const [width,height] of sizes)for(const mode of ['pointer','swing','keys']){
  const stage={getBoundingClientRect:()=>({width,height,left:0,bottom:height})};
  const c=camera(stage,{style:{}});
  const frames=[];
  let prev;
  for(const f of input.slice(0,431)){
    const [x,y]=mode==='swing'?[350,115]:f.entities[0].sim;
    const [px,py]=prev??[x,y];
    const vx=(x-px)*2.25,vy=(y-py)*2.25;
    const grounded=mode==='swing'||(Math.abs(vy)<.04&&(y<67||y<247&&y>244));
    const a=[x,y,vx,vy,0,100,0,0,0,+grounded];
    const left=mode==='swing'?Math.floor(f.step/10)%2:f.step>199&&f.step<=245;
    const aim=mode==='keys'?null:c.aim([left?10:width-10,height/2],true);
    c.follow(a,1000/60,{open:1,aim});
    const r=c.present(1,a);
    const box=[(x-r.left)*r.scale,(y-r.bottom)*r.scale,(r.bottom+r.rise-y-36)*r.scale];
    frames.push({time:f.time,step:f.step,camera:[r.left+r.span/2,r.bottom+r.rise/2,r.scale/4],box});
    prev=[x,y];
  }
  const metrics=comfort({frames,width,height:576});
  const margin=Math.min(...frames.flatMap(({box:[x,b,t]})=>[x-10,width-x-10,b,t]));
  if(!sweep)console.log(width,reduced,mode,metrics.map(m=>m.value),margin.toFixed(1));
  all.push({width,height,reduced,mode,metrics,margin,frames:sweep?undefined:frames});
}
console.log(all.length,'runs, worst peaks', [0,1,2].map(j=>Math.max(...all.map(a=>a.metrics[j].value))));
if(process.argv[2])writeFileSync(process.argv[2],JSON.stringify(all)+'\n');
assert(all.every(a=>a.margin>=0&&a.metrics.every(m=>m.pass)));
