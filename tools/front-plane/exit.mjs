// Inspect the trough in the archived HIGH exit without inferring matter from colour.
import {PNG} from 'playwright-core/lib/utilsBundle';
import {readFileSync,writeFileSync,copyFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const folder='docs/receipts/TEST-W3/',out=folder+'enclosed/';
const key='move-02-runner-exit-2',src=process.argv[2]+'/'+key;
const run=JSON.parse(readFileSync(src+'.json'));
const shot=src+'-8.png';
assert.deepEqual(readFileSync(shot),readFileSync(folder+'water-wake/after-'+key+'-8.png'));
assert.equal(run.sha,JSON.parse(readFileSync(out+'split.json')).before.hash);
const {tick,centres,count,player}=run.frames[8];
assert.equal(centres.length,count[2]);
const {width:w,height:h,data}=PNG.sync.read(readFileSync(shot));
const overlay=new PNG({width:w,height:h});
data.copy(overlay.data);
const hits=new Set(centres.map(([x,y])=>y*w+x));
for(const i of hits)overlay.data.set([74,248,204,255],i*4);
const rows=[];
for(let y=209;y<=223;y++){
  // Start underneath the boot and follow the opening to both banks.
  const at=x=>y*w+x;
  const clear=x=>!data[4*at(x)+3];
  const mid=Math.round(player[0]*run.d);
  assert(clear(mid));
  let l=mid,r=mid;
  while(l>0&&clear(l-1))l--;
  while(r<w-1&&clear(r+1))r++;
  assert(l>0&&r<w-1);
  const n=centres.filter(([x,v])=>v===y&&x>=l&&x<=r).length;
  rows.push({y,l,r,width:r-l+1,centres:n});
  for(const x of [l,r])overlay.data.set([255,70,148,255],at(x)*4);
}
const area=rows.reduce((n,a)=>n+a.width,0),inside=rows.reduce((n,a)=>n+a.centres,0);
assert.equal(inside,0);
copyFileSync(shot,out+'exit.png');
writeFileSync(out+'exit-map.png',PNG.sync.write(overlay));
writeFileSync(out+'exit.json',JSON.stringify({key,sha:run.sha,tick,player,area,inside,rows,centres})+'\n');
console.log({tick,area,inside,first:rows[0],last:rows.at(-1)});
