const el=id=>document.getElementById(id),load=async path=>{
  const res=await fetch(path);
  if(!res.ok)throw Error(path+' '+res.status);
  return res.json();
};
const screen=el('screen'),g=screen.getContext('2d'),bar=el('bar');
const run=el('run'),layer=el('layer'),version=el('version');
let rows=[],pictures=[],sample,game,token=0,serial=0,plots=[];
const cache=new Map(),files=new Map();
function recorded(url){
  if(!files.has(url))files.set(url,load(url));
  return files.get(url);
}
function photo(path){
  if(!cache.has(path)){
    const a=new Image();
    a.src=path;
    cache.set(path,a.decode().then(()=>a));
    if(cache.size>64)cache.delete(cache.keys().next().value);
  }
  return cache.get(path);
}
function arrow(x,y,u,v,name=''){
  const speed=Math.hypot(u,v);
  if(!speed)return;
  const len=Math.min(100,8+speed*.1);
  g.save();g.translate(x,y);g.fillStyle=g.strokeStyle='hsl('+Math.max(20,182-speed*.24)+' 96% 65%)';
  g.shadowBlur=3;g.shadowColor='#000';
  if(name)g.fillText(name,2,-6);
  g.rotate(Math.atan2(v,u));g.beginPath();g.moveTo(0,0);g.lineTo(len,0);g.stroke();
  g.beginPath();g.moveTo(len+2,0);g.lineTo(len-5,-4);g.lineTo(len-5,4);g.fill();g.restore();
}
const format=v=>Number.isFinite(v)?+v.toFixed(3):'–';
function plot(label,values,other=null,path=false){
  const c=document.createElement('canvas'),h=c.height=path?126:86,w=c.width=600;
  const ctx=c.getContext('2d');
  el('charts').append(c);
  const lo=Math.min(0,...values,...(path?[]:other??[])),hi=Math.max(0,...values,...(path?[]:other??[]));
  const a=path?Math.min(...other):rows[0].time,b=path?Math.max(...other):rows.at(-1).time;
  const x=i=>9+(w-18)*((path?other[i]:rows[i].time)-a)/(b-a||1);
  const y=v=>h-8-(h-40)*(v-lo)/(hi-lo||1);
  if(!path)c.onclick=e=>{const t=a+(b-a)*e.offsetX/c.clientWidth;seek(rows.findIndex(f=>f.time>=t))};
  plots.push(i=>{
    ctx.clearRect(0,0,w,h);ctx.font='15px monospace';ctx.fillStyle='#d6e3ec';
    ctx.fillText(label+'   '+format(values[i]),10,20);ctx.fillStyle='#8da4b9';
    ctx.fillText(format(lo)+' … '+format(hi),415,20);
    function line(v,col){
      ctx.strokeStyle=col;ctx.lineWidth=1.6;ctx.beginPath();
      v.forEach((p,j)=>ctx.lineTo(x(j),y(p)));ctx.stroke();
    }
    line(values,'#83dec9');
    if(other&&!path)line(other,'#ffad75');
    ctx.fillStyle='#fff';
    if(path)ctx.fillRect(x(i)-3,y(values[i])-3,6,6);
    else ctx.fillRect(x(i),26,1,h-27);
  });
}
function compare(before,after){
  el('compare').replaceChildren();
  const charts=el('charts'),other=el('compare');
  const lines=[['Player',r=>r.entities[0].screen],['Camera',r=>r.camera],
    ...Object.keys(rows[0].layers).map(k=>[k,r=>r.layers[k]])];
  for(const [name,point] of lines){
    const vel=trace=>rows.map((r,i)=>{
      const a=trace.get(r.time),b=i?trace.get(rows[i-1].time):null;
      if(!a||!b)return 0;
      const x=point(a),y=point(b);
      return Math.hypot(x[0]-y[0],x[1]-y[1])*1000/(a.time-b.time)*
        (name==='Camera'?(a.transform[2]+b.transform[2])*.5:1);
    });
    plot(name+' · px/s',vel(after),vel(before));
    other.append(charts.lastChild);
  }
}
function series(){
  plots=[];el('charts').replaceChildren();
  plot('Script ms / steps × 5',rows.map(f=>f.dt??0),rows.map(f=>f.steps*5));
  if(!game){
    for(const c of sample.charts)plot(c.label+' '+c.unit,rows.map(f=>f[c.key]??0));
    return;
  }
  const delta=(fn,i)=>i?(fn(rows[i])-fn(rows[i-1]))*1000/(rows[i].time-rows[i-1].time):0;
  const rates=fn=>rows.map((_,i)=>delta(fn,i));
  plot('Camera path · y',rows.map(f=>f.camera[1]),rows.map(f=>f.camera[0]),true);
  const pan=j=>rates(f=>f.camera[j]).map((v,i)=>v*(rows[i].transform[2]+rows[Math.max(0,i-1)].transform[2])*.5);
  const vx=pan(0),vy=pan(1);
  const speed=vx.map((x,i)=>Math.hypot(x,vy[i]));
  const diff=v=>v.map((s,i)=>i>0?(s-v[i-1])*1000/(rows[i].time-rows[i-1].time):0);
  const ax=diff(vx),ay=diff(vy);
  const norm=(x,y,skip)=>x.map((v,i)=>i<skip?0:Math.hypot(v,y[i]));
  const acc=norm(ax,ay,2),jerk=norm(diff(ax),diff(ay),3);
  plot('Speed · px/s',speed);plot('Acceleration · px/s²',acc);plot('Jerk · px/s³',jerk);
  plot('Zoom',rows.map(f=>f.camera[2]));
  plot('Particle count',rows.map(f=>f.particles));
  plot('Mean v² · m²/s²',rows.map(f=>f.meanV2));
  const pick=document.createElement('select');
  for(const k of ['player',...Object.keys(rows[0].layers),'grip','muzzle','shot'])
    pick.add(new Option(k,k));
  const spot=plots.length;
  el('charts').append(pick,'   x in cyan · y in orange');
  function velocity(){
    if(plots.length>spot){plots.splice(spot,1);el('charts').lastChild.remove()}
    const pos=f=>f.layers[pick.value]??f.entities.find(e=>e.id.startsWith(pick.value))?.screen;
    const v=j=>rows.map((f,i)=>i&&pos(f)&&pos(rows[i-1])?delta(r=>pos(r)[j],i):0);
    plot('Screen velocity · px/s',v(0),v(1));
    const draw=plots.pop();plots.splice(spot,0,draw);draw(+bar.value);
  }
  pick.onchange=velocity;velocity();
}
async function seek(index){
  const n=++token;
  bar.value=Math.max(0,Math.min(rows.length-1,index));
  const i=+bar.value,f=rows[i],p=rows[Math.max(i-1,0)];
  if(!f)return;
  for(const draw of plots)draw(i);
  el('stamp').textContent='Frame '+(i+1)+' / '+rows.length+'   ·   '+format(f.time)+' ms   ·   '+f.steps+' steps';
  el('readout').textContent=game?['Target     '+f.raw?.map(format).join('  '),'Spring     '+f.smooth.map(format).join('  '),
    'Displayed  '+f.camera.map(format).join('  '),'Paint CPU  '+format(f.renderTime)+' ms   Interval incl. capture '+format(f.elapsed)+' ms',
    'Particles  '+f.particles+'    Peak '+format(f.speed)+' m/s',
    ...f.entities.map(e=>e.id+'   sim '+e.sim.map(format).join(', ')+'   drawn '+e.draw.map(format).join(', '))].join('\n'):'';
  const stack=rows.slice(0,i+1).filter(r=>game?r.img!=null:r.image).slice(-Math.min(24,Math.max(1,+el('count').value)));
  const imgs=await Promise.all(stack.map(r=>photo(game?'data:image/webp;base64,'+pictures[r.img]:'settling/'+r.image)));
  if(n!==token)return;
  const w=sample.width,h=sample.height,l=layer.selectedIndex;
  g.resetTransform();g.clearRect(0,0,960,540);
  const scale=Math.min(960/w,540/h);
  g.translate((960-scale*w)/2,(540-scale*h)/2);g.scale(scale,scale);
  g.imageSmoothingEnabled=false;
  for(let j=imgs.length-1;j>=0;j--){
    g.globalAlpha=j===imgs.length-1?1:.32/(imgs.length-j-1);
    if(game){
      for(let a=0;a<5;a++)if(!l||l===a+1)g.drawImage(imgs[j],0,a*180,320,180,0,0,w,h);
    }else g.drawImage(imgs[j],0,0,w,h);
  }
  g.globalAlpha=1;g.lineWidth=1.6;g.font='14px monospace';
  if(el('vectors').checked){
    if(game&&i){
      const rate=1000/(f.time-p.time);
      for(const e of f.entities){
        const prev=p.entities.find(b=>b.id===e.id);
        if(prev)arrow(...e.screen,...e.screen.map((v,j)=>(v-prev.screen[j])*rate),e.id);
      }
      Object.entries(f.layers).forEach(([key,a],j)=>arrow(140,j*32+32,...a.map((v,k)=>(v-p.layers[key][k])*rate),key));
    }
    for(const [x,y,u,v] of f.flow??[]){
      g.save();g.translate(x,y);g.scale(1/scale,1/scale);arrow(0,0,u,v);g.restore();
    }
  }
  screen.dataset.frame=i;
}
async function openRun(){
  const seq=++serial,key=run.value;
  game=!key.endsWith('.json');
  const base='runs/'+version.value+'-high-144',url=game?base+'.json':'settling/'+key;
  const result=await Promise.all([recorded(url),game?recorded(base+'-images.json'):[],
    game?recorded('runs/'+(version.value==='after'?'before':'after')+'-high-144.json'):null]);
  if(seq!==serial)return;
  [sample,pictures]=result;
  rows=sample.frames.filter(f=>!game||f.phase===key&&f.img!=null);
  el('comfort').hidden=!game;
  el('data').href=url;el('comparison').hidden=layer.parentNode.hidden=!game;
  const metrics=sample.metrics;
  el('scope').textContent=game?'High · 144 Hz · jitter measured during steady travel on ticks 65–106. Select a layer under the zoom chart to inspect its velocity.':sample.scope;
  el('rows').replaceChildren();
  el('title').textContent=(game?'Full run':sample.name)+' · '+metrics.filter(m=>m.pass).length+' / '+metrics.length+' checks passed';
  for(const m of metrics){
    const tr=el('rows').insertRow();
    for(const s of [m.name,m.value,m.limit,m.stops,m.reversals,m.pass?'Pass':'Fail'])tr.insertCell().textContent=s??'–';
    tr.lastChild.className=m.pass?'pass':'fail';
  }
  bar.max=rows.length-1;bar.value=0;
  layer.options[4].disabled=version.value==='before';
  if(layer.selectedIndex===4&&layer.options[4].disabled)layer.selectedIndex=0;
  series();el('pair').hidden=!game;
  if(game){
    const map=d=>new Map(d.frames.map(f=>[f.time,f]));
    const pair=[map(sample),map(result[2])];
    compare(...(version.value==='before'?pair:pair.reverse()));
  }
  await seek(sample.start??Math.floor(rows.length*.72));
}
bar.oninput=()=>seek(+bar.value);
for(const name of ['vectors','layer','count'])el(name).onchange=bar.oninput;
el('prev').onclick=()=>seek(+bar.value-1);el('next').onclick=()=>seek(+bar.value+1);
document.onkeydown=e=>{
  if(['ArrowLeft','ArrowRight'].includes(e.key)&&!e.target.matches('input,select')){
    e.preventDefault();seek(+bar.value+(e.key==='ArrowLeft'?-1:1));
  }
};
run.onchange=version.onchange=openRun;
const initial=await recorded('runs/'+version.value+'-high-144.json');
for(const k of new Set(initial.frames.map(f=>f.phase)))run.add(new Option(k,k));
for(const k of await load('settling/index.json'))run.add(new Option('Sandbox · '+k.slice(0,-5),k));
if([...run.options].some(o=>o.value===location.hash.slice(1)))run.value=location.hash.slice(1);
run.onchange=()=>{history.replaceState(null,'','#'+run.value);openRun()};
await openRun();
