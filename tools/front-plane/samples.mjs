// Baseline, each intermediate pass and the final build. Use the native
// pixels saved by SHOTS. No postprocessing of the screenshots.
import {readFileSync,writeFileSync,copyFileSync} from 'node:fs';
import {PNG} from 'playwright-core/lib/utilsBundle';
import assert from 'node:assert/strict';

const [source,...passes]=process.argv.slice(2);
const dest='docs/receipts/TEST-W3/energy/';
const read=f=>JSON.parse(readFileSync(f+'.json'));
const key='bank-30-ring-2';
const picture=source+'/'+key+'-0.png';
const frame=PNG.sync.read(readFileSync(picture));
const {items}=read(source+'/plan');
const avg=values=>values.reduce((n,x)=>n+x,0)/values.length;
const delta=(a,b)=>avg(a.map((v,i)=>Math.abs(v-b[i])));
const patch=(x,y)=>{
  const rgb=[];
  for(let i=0;i<6;i++)for(let j=0;j<6;j++){
    const base=4*((frame.height-1-y*2-j)*frame.width+x*2+i);
    rgb.push(Array.from(frame.data.slice(base,base+3)));
  }
  const colours=[items['baked beans'].rgb,items.bean.rgb];
  return {x,y,mean:[0,1,2].map(k=>Math.round(avg(rgb.map(p=>p[k])))),
    bean:rgb.filter(p=>delta(p,colours[0])>delta(p,colours[1])).length};
};
const centre=patch(95,16),bank=patch(60,16);
const row=read(source+'/'+key);
assert.deepEqual([centre.mean,bank.mean],row.frames[0].bands[0]);
const bg=[];
for(let x=15;x<=170;x++)if(x<80||x>110)bg.push(patch(x,16));
const closest=bg.toSorted((a,b)=>delta(a.mean,centre.mean)-delta(b.mean,centre.mean))[0];
const colour={centre,bank,closest,background:bg,error:delta(centre.mean,bank.mean),
  closestError:delta(centre.mean,closest.mean),open:row.control[0].bands[0],stock:row.frames[0].count};
const crawl=[];
for(const [i,dir] of [source,...passes].entries()){
  for(const d of [1,2]){
    const r=read(dir+'/move-03-blob-crawl-'+d);
    const first=r.frames[0].blob;
    const path=r.frames.map(f=>f.blob.map((x,j)=>x-first[j]));
    const peak=Math.max(...path.flat().map(Math.abs));
    crawl.push({pass:i,d,sha:r.sha,peak,path,firstPixel:path.findIndex(p=>p.some(v=>Math.abs(v)>=1))});
  }
}
console.log(centre,bank,closest,colour.error,colour.closestError,crawl.map(x=>x.peak));
copyFileSync(picture,dest+'beans.png');
writeFileSync(dest+'samples.json',JSON.stringify({colour,crawl})+'\n');
