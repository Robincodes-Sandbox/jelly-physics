// Tick-exact fixtures with the shipping WASM. No dependence on wall clock or refresh rate.
import {createRequire} from 'node:module';
import {writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [base,phase='C0',scale='0.0375',group='main']=process.argv.slice(2);
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
try{
  const page=await browser.newPage({ignoreHTTPSErrors:true});
  const url=new URL('?trace-controls',base).href;
  await page.route(url,r=>r.fulfill({contentType:'text/html',body:'<canvas></canvas>'}));
  await page.goto(url);
  page.on('console',e=>{if(e.text().startsWith('probe '))console.log(e.text());});
  const errors=[];
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',e=>{if(/rust panic|device lost|While validating|\[Invalid /.test(e.text()))errors.push(e.text().slice(0,140));});
  await page.mouse.click(12,12);
  const {traces,pics}=await page.evaluate(run,{base,scale:Number(scale),group});
  assert.deepEqual(errors,[]);
  for(const [name,img] of Object.entries(pics)){
    const prefix=name.startsWith('film-')?'target/'+phase:'docs/controls/shots/'+phase+(group==='review'?'-review':'');
    await writeFile(prefix+'-'+name+'.png',Buffer.from(img.split(',')[1],'base64'));
  }
  const fields='tick axis press held trigger x y vx vy grounded health wet trapped particles enemyX enemyHP flash kick clear angle pose gelX gelY gelTop'+(group==='review'?' [fall only: dustPixels ...toneHz]':'');
  await writeFile('docs/controls/data/'+phase+(group==='main'?'-ticks':'-'+group)+'.json',JSON.stringify({scale:Number(scale),fields,traces})+'\n');
  for(const [k,a] of Object.entries(traces)){
    const at=(i)=>Math.max(...a.map(r=>r[i]));
    console.log(k,'x',a.at(-1)[5],'rise',+(at(6)-a[9][6]).toFixed(2),'vy',at(8),'min',Math.min(...a.map(r=>r[8])),'land',a.find(r=>r[9])?.[0]);
  }
}finally{await browser.close();}

async function run({base,scale,group}){
  const mod=await import(new URL('viewer/gpu/jp_webgpu.js',base));await mod.default();
  const c=document.querySelector('canvas'),w=c.width=320,h=c.height=260;
  const sub=GPUQueue.prototype.submit;
  let q;
  GPUQueue.prototype.submit=function(...a){q=this;return sub.apply(this,a);};
  const v=await mod.GpuView.create_sandbox(c,w-8,h-4,scale,scale,50000);
  v.game_world(w,h);v.set_lighting(false);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  const traces={},pics={};
  const fx=group==='review'?await import(new URL('viewer/play-contact.js',base)).catch(()=>null):null;
  const sounds=[];
  if(fx){
    const start=OscillatorNode.prototype.start;
    OscillatorNode.prototype.start=function(...args){
      if(this.context.state==='running')sounds.push(this.frequency.value);
      return start.apply(this,args);
    };
    fx.enableAudio();
  }
  const layer=document.createElement('canvas');
  layer.width=w;layer.height=h;
  const ctx=layer.getContext('2d');
  const paint=(m,...p)=>v.paint(ids[m],...p);
  const round=n=>+n.toFixed(4);
  async function play(name,n=112){
    const a=traces[name]=[],[kind,extra]=name.split('-'),val=+extra;
    const effects=kind==='fall'?fx?.contactEffects():null;
    console.log('probe '+name);
    await new Promise(requestAnimationFrame);
    v.reset();v.erase(4,4,w-4,h-4);
    const edge=kind==='edge',drop=['buffer','drop'].includes(kind);
    // Erase is queued. Flush it before seeding the next fixture's loose particles.
    v.sense();v.step(0,0,false,false,0,0,0,0);await q.onSubmittedWorkDone();
    const down=kind==='downhill', top=edge?102:down?60:20;
    paint('rock',4,4,edge?100:down?93:w-4,top);
    if(down){
      for(let i=0;i<35;i++)paint('rock',93+i,4,94+i,59-i);
      paint('rock',128,4,w-4,25);
    }
    if(kind==='heap')for(let i=0;i<19;i++)paint('sand',89+i*2,20+i,196-i*2,21+i);
    if(kind==='pit'||kind==='dive'||kind==='sink'){
      paint('rock',4,20,32,55);paint('rock',103,20,w-4,55);
    }
    if(kind==='stride')paint('rock',91+val,20,265,23);
    if(kind==='toe')paint('rock',91+val,20,265,24);
    if(kind==='step')paint('rock',103,20,265,20+val);
    if(kind==='chip')paint('rock',103,20,104,21);
    if(kind==='slope')for(let j=0;j<24;j++)paint('rock',90+4*j,20,94+4*j,21+j);
    if(kind==='roof')paint('rock',20,68,120,80);
    if(kind==='lip')paint('rock',69,68,114,80);
    if(kind==='corner')paint('rock',71,68,114,80);
    if(v.spawn_runner(64,drop?207:top+18+(kind==='fall'||kind==='phase'?val:0))==null)throw Error('spawn '+name);
    if(['water','jelly','sand'].includes(kind))paint(kind,4,20,316,kind==='sand'?39:79);
    if(kind==='gel'&&v.spawn_gelatin_sized(114,47,ids.lava,0)==null)throw Error('gel');
    if(kind==='pit'||kind==='dive'||kind==='sink')paint('water',32,20,103,55);
    if(kind==='mob'||kind==='duo'){
      for(const x of (kind==='duo'?[30,101]:[42,86]))if(v.spawn_robot(0,x,30)==null)throw Error('mob');
    }
    if(kind==='spray'&&v.spawn_robot(val,120,val?52:30)==null)throw Error('spray');
    if(kind==='hit'&&v.spawn_robot(0,177,30)==null)throw Error('target');
    let left=-1;
    for(let t=0;t<n;t++){
      let axis=0,jump=false,held=false,trigger=false;
      if(kind==='stop'||kind==='turn')axis=t<10?0:t<32?1:kind==='turn'?-1:0;
      if(['toe','stride','downhill','heap','face','edge','step','slope','chip','sand'].includes(kind))axis=t>=10?1:0;
      if(kind==='jump'||kind==='air'||kind==='corner'||kind==='lip'||kind==='roof'||kind==='double'){
        jump=t===10||(kind==='double'&&t===21);held=t>=10 && t<10+(val||50);
        if(kind==='air'&&t>=16)axis=t<28?1:-1;
      }
      if(kind==='airturn'){axis=t<10?0:t<36?1:-1;jump=t===26;held=t>=26&&t<55;}
      if(kind==='gel'){axis=t>=20?1:0;jump=t===20;held=t>=20&&t<20+val;}
      if(kind==='pit'||kind==='dive'||kind==='sink'){
        held=t>=24&&(kind==='pit'||t<35);jump=t===24;axis=kind==='pit'&&t>=32?1:0;
      }
      if(edge&&left>=0)jump=t===left+val;
      if(kind==='buffer')jump=t===traces.drop.find(r=>r[9])[0]-val;
      if(jump)held=true;
      if(kind==='water'||kind==='jelly'){held=t>=25&&t<75;jump=t===25;}
      if(kind==='hit'||kind==='jet')trigger=t>=10&&t<40;
      if(kind==='spray')trigger=t>=10&&t<100;
      const hose=kind==='jet'||kind==='spray';
      if(hose){v.runner_hose(ids.water);v.runner_hose_pressure(120000);}
      const target=kind==='spray'?v.robot_state():[];
      v.runner_swim(held);v.runner_input(axis,jump,kind==='dive'&&t>=35,target[2]??(kind==='face'?12:254),target.length?target[3]+9:kind==='hit'?28:60,trigger,hose?5:4);
      v.sense();v.step(0,0,false,false,0,0,0,0);
      let timer;
      try{await Promise.race([q.onSubmittedWorkDone(),new Promise((_,reject)=>{timer=setTimeout(()=>reject(Error('GPU stall '+name+' '+t+' '+v.vmax()+' '+v.substeps())),1500);})]);}
      finally{clearTimeout(timer);}
      const r=v.runner_state(),b=v.robot_state();
      if(!r.length||!r.every(Number.isFinite)||v.failed()||v.substeps()>=v.substep_cap()||Math.max(v.body_speed(),v.vmax())>=35)throw Error(name+' unsafe tick '+t);
      if(edge&&left<0&&t>10&&!r[9])left=t;
      const gel=kind==='gel'?v.gelatin_state():[];
      a.push([t,axis,+jump,+held,+trigger,r[0],r[1],r[2],r[3],r[9],r[5],r[10],r[8],v.particles(),b[2]??-1,b[6]??-1,b[7]??0,r[19],r[20],r[18],r[4],gel[2]??0,gel[3]??0,gel.length>2?Math.max(...gel.slice(8).filter((_,i)=>i%2)):0].map(round));
      if(kind==='fall'&&group==='review'){
        ctx.clearRect(0,0,w,h);
        effects?.paint(ctx,1,[0,h],r,t);
        const p=ctx.getImageData(0,0,w,h).data;
        let dust=0;
        for(let i=0;i<p.length;i+=4)if(p[i]===207&&p[i+1]===186&&p[i+2]===147)dust++;
        a.at(-1).push(dust,...sounds.splice(0));
        if(t<35&&t%3===0){
          v.present();
          ctx.globalCompositeOperation='destination-over';
          ctx.drawImage(c,0,0);
          ctx.globalCompositeOperation='source-over';
          pics[name+'-'+t]=layer.toDataURL();
        }
      }
      if(group==='review'&&['jump-5','sand','dive','heap'].includes(name)){
        v.present();
        const frame=document.createElement('canvas');frame.width=w;frame.height=h;
        frame.getContext('2d').drawImage(c,0,0);
        pics['film-'+name+'-'+t]=frame.toDataURL();
      }
      if(t%16===0)await new Promise(requestAnimationFrame);
      if(['duo','phase-79','phase-80','gel-1','gel-40','downhill','step-4','mob','spray-0','pit','heap','face','lip','jump-1','jump-40','corner','roof','step-3','jet','hit','water','jelly','sand','slope'].includes(name)&&[12,21,28,43,63,88].includes(t)){
        v.present();const f=document.createElement('canvas');f.width=w;f.height=h;
        f.getContext('2d').drawImage(c,0,0);pics[name+'-'+t]=f.toDataURL();
      }
    }
    if(['sand','jelly','water'].includes(name)&&a[25][13]<1000)throw Error('empty material '+name);
  }
  if(group==='mantle'){
    for(const name of ['gel-1','gel-5','gel-40'])await play(name);
    return {traces,pics};
  }
  if(group==='review'){
    for(const name of ['stop','jump-1','jump-3','jump-4','jump-5','jump-6','jump-8','jump-40','gel-5','gel-40','sink','dive','fall-80','sand','heap'])await play(name);
    return {traces,pics};
  }
  if(group==='extra'){
    for(const key of ['stride','toe'])for(let i=0;i<12;i++)await play(key+'-'+i,82);
    for(const h of [59,60,61,79,80,81])await play('phase-'+h,84);
    await play('duo',220);
    return {traces,pics};
  }
  for(const name of ['stop','turn','jump-1','jump-5','jump-12','jump-40','air','corner','roof','double','drop','chip','step-1','step-2','step-3','step-4','step-5','step-8','step-10','slope','hit','jet','water','sand','jelly','airturn','downhill','face','heap','pit','dive','lip','fall-30','fall-60','fall-80','fall-120','mob','spray-0','spray-1','gel-1','gel-40'])await play(name);
  for(const delay of [1,2,3,4,5,6,7,8]){await play('edge-'+delay,94);await play('buffer-'+delay,102);}
  return {traces,pics};
}
