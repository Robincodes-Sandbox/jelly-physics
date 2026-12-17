const $=id=>document.getElementById(id)
const {rows,materials:m,profiles,ledger,cadence}=await fetch('matrix.json').then(r=>r.json())
const n=m.length-1, grid=$('matrix'), ctx=grid.getContext('2d')
const lookup=new Map(rows.flatMap(r=>[ [r.pair.join(),r], [r.pair.slice().reverse().join(),r] ]))
const names=pair=>pair.map(i=>m[i].name).join(' + ')
const fmt=(x,d=3)=>x==null?'–':x.toFixed(d)
const active=rows.filter(r=>r.series[0][1])
$('summary').textContent=rows.length+' chambers · '+active.length+' with particles · '+active.filter(r=>r.settle).length+' reached sustained sleep by 6 s · '+active.filter(r=>r.replay).length+' replay flags before repair'
const metrics={replay:[1,'Replay differed at any sampled tick'],jitter:[.05,'Motion above 0.05 px per tick'],creep:[.5,'Mean surface drift above 0.5 px in the final second'],mirrorDx:[1,'Reflected centroid error above 1 px'],translated:[1,'Translated centroid error above 1 px'],deltaMass:[.0001,'Net mobile mass changed by more than 0.1 g'],sleepDrift:[0,'Positions changed despite both frames reporting sleep']}
function cell(x,y){return lookup.get([x,y].join())}
function draw(){
 const k=$('metric').value,[limit,title]=metrics[k],flag=r=>Math.abs(r[k]||0)>limit
 const a=+$('a').value,b=+$('b').value
 for(let x=1;x<=n;x++)for(let y=1;y<=n;y++){
   const r=cell(x,y)
   ctx.fillStyle=!r.series[0][1]?'#344257':flag(r)?'#ff976c':'#22857d'
   ctx.fillRect(10*x-10,10*y-10,9,9)
 }
 ctx.strokeStyle='white';ctx.lineWidth=2;ctx.strokeRect(a*10-10,b*10-10,9,9)
 $('legend').textContent=title+' · '+active.filter(flag).length+' flagged in amber. Grey chambers contain no mobile particles.'
}
function chart(row,key,label,colour){
 const c=document.createElement('canvas');c.width=720;c.height=119;$('charts').append(c)
 const g=c.getContext('2d'),ys=row.series.map(s=>s[key]||0)
 const lo=Math.min(...ys),hi=Math.max(...ys)
 g.font='17px monospace';g.fillStyle=colour
 g.fillText(label+'    '+fmt(lo,5)+' to '+fmt(hi,5),12,23)
 g.strokeStyle='#354457';g.fillStyle='#9baec7';g.font='14px monospace'
 for(let t=0;t<=6;t++){const x=15+t*113;g.fillRect(x,34,1,59);g.fillText(t+'s',x-5,110)}
 g.beginPath();g.strokeStyle=colour;g.lineWidth=2
 row.series.forEach((s,i)=>g.lineTo(15+s[0]/60*113,90-53*(ys[i]-lo)/(hi-lo||1)))
 g.stroke()
}
const table=(id,rs)=>$(id).innerHTML=rs.map(r=>'<tr>'+r.map(v=>'<td>'+v+'</td>').join('')+'</tr>').join('')
function inspect(){
 const a=+$('a').value,b=+$('b').value,r=cell(a,b),last=r.series.at(-1)
 draw();$('charts').replaceChildren()
 if(last[1]){
  chart(r,5,'Awake kinetic energy · J','#7ce2cf')
  chart(r,2,'Asleep fraction','#9dafff')
  chart(r,9,'Surface spread · px','#ffba85')
 }
 const describe=c=>Object.entries(c).map(([k,v])=>v+' '+m[k].name).join(', ')||'–'
 table('stats',[
 ['First tick',describe(r.start)],['Final tick',describe(r.end)],['First replay mismatch',r.replay||'none'],
 ['Sustained sleep',r.settle?fmt(r.settle/60,2)+' s':'–'],
 ['Motion / sleep motion · px',fmt(r.jitter,5)+' / '+fmt(r.sleepDrift,5)],
 ['Surface creep · px',fmt(r.creep)],['Mirror / tile shift · px',fmt(r.mirrorDx)+' / '+fmt(r.translated)],
 ['Vertical swap · horizontal change',fmt(r.layerDx)+' px'],
 ['Mobile mass change · g',fmt(1000*r.deltaMass)],['Enthalpy change · J',fmt(r.deltaHeat)],
 ['Held / boiled / dissolved · g',last.slice(6,9).map(v=>fmt(v*1000)).join(' / ')],
 ['Flank / friction angle · degrees',fmt(r.angle,1)+' / '+[...new Set([a,b].filter(i=>m[i].family==='Granular').map(i=>m[i].angle))].join(', ')]])
 $('note').textContent=last[1]?'Flank slope is a small-chamber diagnostic. A mixture or cohesive block need not match the friction angle. The boiled value counts partial loss on surviving particles.':'Solid masks and gaseous steam have no particle trajectory in this test.'
}
for(const id of ['a','b']){
 m.slice(1).forEach((v,i)=>$(id).add(new Option(v.name,i+1)))
 $(id).onchange=inspect
}
function coords(e){return [e.offsetX,e.offsetY].map(v=>1+Math.min(n-1,Math.floor(v*n/grid.clientWidth)))}
grid.onclick=e=>{[$('a').value,$('b').value]=coords(e);inspect()}
grid.onmousemove=e=>{$('hint').textContent=names(coords(e))}
$('metric').onchange=draw
$('a').value=2;$('b').value=3;inspect()
$('runs').textContent=Object.values(cadence).every(r=>!r.length)?'All nine combinations matched at 6 samples through tick 20. Low, high and ultra each ran at 30, 60 and 144 Hz.':'Some checksums differ. See raw metrics.'
table('profile',[['Material','Median','p95','Kernel · ms'],...profiles.sort((a,b)=>b.median-a.median).map(r=>[names([...new Set(r.pair)]),r.median,r.p95,r.kernels[0]?.slice(0,2).join(' · ')||'–'])])
table('balance',[['Group','Initial kg','Residual g','Initial MJ','Residual J'],...ledger.map(r=>[r.batch,fmt(r.kg),fmt(r.massError*1000),fmt(r.J/1e6),fmt(r.heatError)])])

const {before,after}=await fetch('phase.json').then(r=>r.json())
$('replay').textContent=before.mismatches.toLocaleString()+' mismatched chamber snapshots before the fix, '+after.mismatches+' after, out of '+after.samples.toLocaleString()+'. Reversing the order of 4,096 freezing glass pixels changed 223 survivors before the fix and zero afterwards.'
const p=$('phase').getContext('2d')
p.font='16px monospace'
for(const [i,[batch,tick,bad]] of before.series.entries()){
  const x=60+i*10
  p.fillStyle='#ff976c'
  if(tick===1)p.fillText('Group '+batch,x,19)
  p.fillRect(x,110-bad*.37,8,bad*.37)
  p.fillStyle='#7ce2cf'
  p.fillRect(x,112-after.series[i][2]*.37,8,2+after.series[i][2]*.37)
}
p.fillText('0',30,114)
p.fillStyle='#ff976c'
p.fillText('220',10,37)
