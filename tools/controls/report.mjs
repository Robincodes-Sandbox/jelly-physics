import {readFileSync,writeFileSync} from 'node:fs';
import assert from 'node:assert/strict';
const phase=process.argv[2]||'C0', stem='docs/controls/data/'+phase+'-';
const read=k=>JSON.parse(readFileSync(stem+k+'.json'));
const fix=x=>+x.toFixed(2);
const out={};
for(const mode of ['desktop','phone']){
  const d=/^S[012]$/.test(phase)?JSON.parse(readFileSync('docs/controls/data/C'+phase[1]+'-'+mode+'.json')):read(mode),a=d.frames;
  const event=d.events.find(e=>e[2]==='KeyD'||e[5]==='KeyD')[0];
  const first=a.findIndex(r=>r[0]>=event), move=a.findIndex((r,i)=>i>=first&&r[2]>a[first-1][2]);
  assert.ok(move>=first&&first>0);
  const f=a.filter(r=>r[0]>=d.times.timed&&r[0]<d.times.end);
  const dt=f.slice(1).map((r,i)=>fix(r[0]-f[i][0])).sort((x,y)=>x-y);
  const flash=a.filter(r=>r[18].some((v,i)=>i%8===7&&v>0));
  assert.ok(f.every(r=>r[13]===120000&&r[19][5])&&flash.length);
  const span=i=>fix(Math.max(...a.map(r=>r[i]))-Math.min(...a.map(r=>r[i])));
  out[mode]={samples:a.length,loaded:f.length,tps:fix(1000*(f.at(-1)[1]-f[0][1])/(f.at(-1)[0]-f[0][0])),
    ms:[.5,.95,1].map(p=>dt[Math.ceil(dt.length*p)-1]),latency:[fix(a[move][0]-event),move-first+1,a[move][1]-a[first-1][1]],
    flash:flash.length,startAim:a[0][19].slice(3,5),cameraSpan:[span(16),span(17)],runnerSpan:[span(2),span(3)],
    peak:fix(Math.max(...f.map(r=>r[12]))),maxSub:Math.max(...f.map(r=>r[10])),gain:f.at(-1)[9]-f[0][9]};
}
if(process.argv[3]==='frames'){
  writeFileSync(stem+'load.json',JSON.stringify(out,null,2)+'\n');
  console.log(JSON.stringify(out));
  process.exit(0);
}
const {traces:t,scale=.015}=read('ticks');
const max=(a,i)=>Math.max(...a.map(r=>r[i]));
const jumps=[1,5,12,40].map(n=>{
  const a=t['jump-'+n],peak=max(a,6);
  return [n,fix(peak-a[9][6]),a.filter(r=>r[6]>=peak-1).length,a.find(r=>r[0]>12&&r[9])[0]-10];
});
const when=(a,start,test)=>a.find(r=>r[0]>=start&&test(r[7]))[0]-start+1;
const full=max(t.stop,7)-.001;
out.motion={scale,jumps,top:when(t.stop,10,x=>x>=full),stop:when(t.stop,32,x=>x===0),reverse:when(t.turn,32,x=>x<0),
  fullReverse:when(t.turn,32,x=>x<=-full),airReverse:t.airturn?when(t.airturn,36,x=>x<0):when(t.air,28,x=>x<0),airGain:t.air[16][7],corner:fix(max(t.corner,6)-t.corner[9][6]),
  edge:[],buffer:[]};
for(const key of ['edge','buffer'])for(let n=1;n<=8;n++)if(max(t[key+'-'+n],8)>1)out.motion[key].push(n);
console.log(JSON.stringify(out));
writeFileSync(stem+'summary.json',JSON.stringify(out,null,2)+'\n');
