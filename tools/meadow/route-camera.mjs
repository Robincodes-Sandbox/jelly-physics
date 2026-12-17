import {camera} from '../../public/game/camera.js';
import {readFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const {rows}=JSON.parse(readFileSync(process.argv[2]+'/climb.json'));
const c=camera(),trace=[];
for(const [,,,...a] of rows){
  c.follow([a[0],a[1],a[2],a[3],0,a[4],0,0,0,a[5]],1000/60);
  trace.push([c.left+c.span/2,c.bottom+c.rise/2,c.zoom,a[0]-c.left,c.left+c.span-a[0],a[1]-c.bottom,c.bottom+c.rise-a[1]-36]);
}
writeFileSync(process.argv[2]+'/route-camera.json',JSON.stringify(trace)+'\n');
const maxJerk=[0,1].map(i=>Math.max(...trace.slice(3).map((a,t)=>Math.abs(a[i]-3*trace[t+2][i]+3*trace[t+1][i]-trace[t][i]))));
const margins=[3,4,5,6].map(i=>Math.min(...trace.map(a=>a[i])));
console.log({maxJerk,margins});
assert(margins.every(m=>m>=0));
assert(maxJerk.every(j=>j<.75));
