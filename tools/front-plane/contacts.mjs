// #464. Compare two renders of one state, including two real hollows.
import {copyFileSync,readFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
import {PNG} from 'playwright-core/lib/utilsBundle';

const out='docs/receipts/TEST-W3/enclosed/',source=process.argv[2]+'/';
const result={};
function pair(name,key,t){
  const base=source+key;
  const {sha,frames,d}=JSON.parse(readFileSync(base+'.json'));
  const {tick,centres,count,prior,markers,gaps,missing,supported,player,blob}=frames[t];
  assert.equal(centres.length,Object.values(count).reduce((a,b)=>a+b));
  assert(prior);
  const row=result[name]={key,t,tick,sha,count,blob,player,prior,after:{markers,gaps,missing,supported}};
  const pictures=['-prior',''].map((suffix,j)=>{
    const path=base+'-'+t+suffix;
    for(const mode of name.startsWith('sand')?['','-all']:['']){
      copyFileSync(path+mode+'.png',out+name+(j?'-after':'-before')+mode+'.png');
    }
    return PNG.sync.read(readFileSync(path+'.png'));
  });
  let added=0;
  const [a,b]=pictures.map(q=>q.data);
  assert.equal(a.length,b.length);
  for(let i=0;i<a.length;i+=4){
    if(a.readUInt32LE(i)===b.readUInt32LE(i))continue;
    assert.equal(a[i+3],0);
    assert.equal(b[i+3],255);
    added++;
  }
  row.added=added;
  return {row,centres,clear:pictures.map(({width,data})=>(x,y)=>!data[4*(y*width+x)+3]),d};
}
const sand=pair('sand','pour-03-blob-onto-1',26).row;
assert(sand.prior.gaps.enclosed>0);
assert(sand.after.missing===0&&sand.after.supported>=sand.prior.supported);
assert(sand.after.markers.seams<sand.prior.markers.seams);

// Keep the simultaneous HIGH sample, even when the wider air
// gap leaves a more prominent line of inspector markers.
pair('sand-high','pour-03-blob-onto-2',26);
const bank=pair('bank','flow-30-vessel--1-2',22);
bank.row.box=[125,206,169,223];
for(let y=206;y<=223;y++)for(let x=125;x<=169;x++){
  for(const clear of bank.clear)assert(clear(x,y));
}
const exit=pair('trough','move-02-runner-exit-2',8);
const mid=Math.round(exit.row.player[0]*exit.d);
exit.row.opening=exit.clear.map(clear=>{
  const rows=[];
  for(let y=209;y<=223;y++){
    assert(clear(mid,y));
    let l=mid,r=mid;
    while(l>0&&clear(l-1,y))l--;
    while(r<192*exit.d-1&&clear(r+1,y))r++;
    assert(l>0&&r<192*exit.d-1);
    assert(!exit.centres.some(([x,v])=>v===y&&x>=l&&x<=r));
    rows.push({y,l,r,width:r-l+1});
  }
  return {area:rows.reduce((n,r)=>n+r.width,0),rows};
});
assert.equal(new Set(Object.values(result).map(r=>r.sha)).size,1);
writeFileSync(out+'pair.json',JSON.stringify(result,null,2)+'\n');
console.log(sand,exit.row.opening.map(o=>o.area));
