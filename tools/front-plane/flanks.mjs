// Rank the original 58 flagged runs by frame, then independently re-count
// the selected screenshots and flood the connected air at the vessel centre.
import {readFileSync,writeFileSync,copyFileSync,mkdirSync} from 'node:fs';
import {gunzipSync} from 'node:zlib';
import {PNG} from 'playwright-core/lib/utilsBundle';
import assert from 'node:assert/strict';
const root='docs/receipts/TEST-W3/',dest=root+'paths/',src=process.argv[2]+'/';
mkdirSync(dest,{recursive:true});
const flags=JSON.parse(readFileSync(root+'energy/explained.json'));
const ranked=[];
for(const d of [1,2]){
  const runs=JSON.parse(gunzipSync(readFileSync(root+'energy/ticks-'+d+'.json.gz')));
  for(const {c,frames} of runs){
    const key=c.key+'-'+d;
    if(!flags[key]?.motion)continue;
    for(const {t,missing,supported} of frames)if(missing)ranked.push({key,t,missing,supported,d});
  }
}
assert.equal(new Set(ranked.map(x=>x.key)).size,58);
const worst=ranked.sort((a,b)=>b.missing-a.missing).slice(0,3);
for(const row of worst){
  const {key,t,d}=row;
  const run=JSON.parse(readFileSync(src+key+'.json'));
  assert.equal(run.c.shape,'vessel');
  assert.equal(run.frames[t].missing,row.missing);
  const file=key+'-'+t+'.png';
  const {width:w,height:h,data}=PNG.sync.read(readFileSync(src+file));
  const solid=(x,y)=>data[4*(x+w*(h-y-1))+3]>=240;
  const mid=96*d;
  const air=new Set(),queue=[[mid,23*d]];
  while(queue.length){
    const [x,y]=queue.pop();
    if(air.has(x+y*w)||solid(x,y))continue;
    // This component must stay strictly inside the 22 play-pixel box.
    assert(x>85*d&&x<107*d&&y>12*d&&y<34*d);
    air.add(x+y*w);
    queue.push([x-1,y],[x+1,y],[x,y-1],[x,y+1]);
  }
  let inside=0,outside=0,supported=0;
  for(let y=12*d;y<34*d;y++){
    let backed=true;
    for(let k=14*d;k<17*d;k++)for(const sign of [-1,1])
      if(!solid(mid+sign*k,y)||!solid(mid+sign*k,y+2*d))backed=false;
    if(!backed)continue;
    for(let x=mid-10*d;x<mid+10*d;x++){
      supported++;
      if(!solid(x,y))air.has(x+y*w)?inside++:outside++;
    }
  }
  assert.equal(supported,row.supported);
  assert.equal(inside+outside,row.missing);
  Object.assign(row,{file,air:air.size,inside,outside});
  copyFileSync(src+file,dest+file);
}
writeFileSync(dest+'flanks.json',JSON.stringify(worst,null,2)+'\n');
console.table(worst);
