// SHOTS=3,15,35 on the three recorded HIGH cases. Native image
// coordinates, top left origin. Preserve the raw strips and both runs.
import {PNG} from 'playwright-core/lib/utilsBundle';
import {copyFileSync,readFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const [before,after]=process.argv.slice(2);
const out='docs/receipts/TEST-W3/coverage/';
const cases=[
 ['flow-21-vessel-1-2-35',[180,190,204,208],'Paint inside the dry vessel · px'],
 ['move-02-crate-drag-2-15',[175,192,202,205],'Paint in the wake above the water · px'],
 ['geometry-15-chamber-deep-lower-2-3',[171,198,211,224],'Peak difference from the honey bank · green channel']
];
const rows=cases.map(([name,rect,metric],i)=>{
 const key=name.slice(0,name.lastIndexOf('-'));
 const pair=[before,after].map((src,j)=>{
   const shot=src+'/'+name+'.png';
   const a=PNG.sync.read(readFileSync(shot));
   assert.equal(a.width,384);assert.equal(a.height,248);
   const [x0,y0,x1,y1]=rect;
   const at=(x,y,k)=>a.data[4*(y*a.width+x)+k];
   let green=0,paint=0;
   for(let y=y0;y<y1;y++)for(let x=x0;x<x1;x++){
     if(at(x,y,3))paint++;
     green=Math.max(green,Math.abs(at(x,y,1)-at(120,y,1)));
   }
   const image=(j?'revised-':'observed-')+name+'.png';
   copyFileSync(shot,out+image);
   const run=JSON.parse(readFileSync(src+'/'+key+'.json'));
   return {image,sha:run.sha,value:i===2?green:paint};
 });
 assert(pair[0].value>0&&pair[1].value<=(i===2?1:0),name);
 console.log(key,pair[0].value,pair[1].value);
 return {key,rect,metric,pair};
});
writeFileSync(out+'strips.json',JSON.stringify(rows,null,2)+'\n');
