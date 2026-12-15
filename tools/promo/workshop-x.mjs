// Capture the player and material passes at fixed simulation ticks, off the browser clock.
import { createRequire } from 'node:module';
import { mkdirSync, writeFileSync } from 'node:fs';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const base=process.env.JELLY_URL||'http://127.0.0.1:8796/';
const every=Number(process.env.EVERY||1);
const shots={
  crest:['ruins',384,216,.015,107],
  leap:['city',272,153,.0375,156],
  kiln:['cavern',320,180,.015,176],
  mill:['dunes',320,180,.015,176],
  drops:['aurora',320,180,.022,94],
  race:['ruins',352,198,.0375,183],
  bounce:['aurora',320,180,.022,190],
  pins:['observatory',384,216,.015,80],
  swirl:['observatory',384,216,.015,192]
};
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
try{
  for(const name of process.argv.length>2?process.argv.slice(2):Object.keys(shots)){
    const [sky,width,height,s,end]=shots[name];
    const page=await browser.newPage({ignoreHTTPSErrors:true,reducedMotion:'reduce'});
    const path='target/reel/'+name;
    mkdirSync(path,{recursive:true});
    const url=new URL('?capture',base).href;
    await page.route(url,r=>r.fulfill({contentType:'text/html',body:'<main><div><canvas></canvas></div></main>'}));
    await page.goto(url);
    page.on('pageerror',e=>console.error(e.message));
    page.on('console',e=>{if(e.type()==='error'||e.text().startsWith('take'))console.log(e.text().slice(0,250));});
    await page.exposeFunction('save',(t,img)=>writeFileSync(path+'/'+t+'.png',Buffer.from(img.split(',')[1],'base64')));
    console.log(name,await page.evaluate(record,{base,sky,width,height,s,end,every,name}));
    await page.close();
  }
}finally{await browser.close();}

async function record({base,sky,width,height,s,end,every,name}){
  const gpu=await import(new URL('viewer/gpu/jp_webgpu.js',base));await gpu.default();
  const c=document.querySelector('canvas'),w=c.width=width+16,h=c.height=height+12+(height%2)+(['swirl','mill','kiln'].includes(name)?(name==='mill'?86:40):0);
  let queue;
  const submit=GPUQueue.prototype.submit;
  GPUQueue.prototype.submit=function(...a){queue=this;return submit.apply(this,a);};
  const v=await gpu.GpuView.create_sandbox(c,w-8,h-4,s,s,Math.ceil(w*h*.9));
  v.game_world(w,h);
  for(const id of ['slots','runner-material','hose-power','hose-strength','hose-reading','play-toggle','runner-hud','joint-hud','work-player','work-light','hp','hp-fill','work-speed','work-power','launch','joint-close']){
    const el=document.createElement(id==='runner-material'?'select':'div');el.id=id;document.body.append(el);
  }
  const play=await import(new URL('viewer/workshop.js',base));
  play.install(v,c,w,h,0,0,1);
  const layer=document.querySelector('canvas.workshop');
  const bg=await import(new URL('viewer/backdrop.js',base));
  bg.choose(sky);bg.attach(c,v,w,h,s);
  v.set_lighting(true);v.set_pour_depth(true);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  const box=(m,l,b,r,t)=>v.paint(ids[m],l,b,r,t);
  const slab=(l,b,r,t)=>box('rock',l,b,r,t);
  const gel=(x,y,m,size)=>v.spawn_gelatin_sized(x,y,ids[m],size);
  const dot=(m,x,y,r)=>{
    for(let j=-r;j<=r;j++){
      const u=Math.round(Math.sqrt(r*r-j*j));
      box(m,x-u,y+j,x+u+1,y+j+1);
    }
  };
  const f=document.createElement('canvas');f.width=width;f.height=height;
  const g=f.getContext('2d');
  const mid=w/2;
  let run=false;
  if(name==='crest'){
    slab(4,4,w-4,18);
    box('water',4,18,w-4,50);
    box('water',4,50,88,208);box('water',w-88,50,w-4,208);
    dot('honey',mid,161,41);
  }
  if(name==='leap'){
    slab(4,4,w-4,18);slab(4,18,74,47);slab(127,18,169,42);
    box('turf',4,47,74,51);box('turf',127,42,169,46);
    box('water',74,18,127,32);box('sand',200,18,w-4,98);
    run=true;v.spawn_runner(25,69);v.runner_hose(ids.water);v.runner_hose_pressure(75000);
  }
  if(name==='kiln'){
    slab(4,4,w-4,16);box('snow',4,16,w-4,56);
    slab(4,56,90,102);slab(w-90,56,w-4,102);
    box('lava',4,102,88,137);box('lava',w-88,102,w-4,137);
  }
  if(name==='mill'){
    slab(4,4,w-4,15);
    for(const x of [mid-52,mid+52])console.log('take mill',v.workshop_place(4,x,78,x<mid?-1:1,2));
    box('sand',4,15,w-4,34);
    for(const x of [mid-55,mid+55])dot('sand',x,163,26);
    dot('snow',mid,229,36);
  }
  if(name==='drops'){
    slab(4,4,w-4,15);slab(4,15,62,42);slab(w-62,15,w-4,42);
    box('water',62,15,w-62,35);
    console.log('take drops',gel(72,111,'water',0),gel(mid,132,'lava',2),gel(w-72,149,'orange juice',0));
  }
  if(name==='race'){
    slab(4,4,w-4,16);
    for(const [l,r,b] of [[4,76,64],[122,184,83],[225,270,66],[315,w-4,76]]){
      slab(l,16,r,b);box('brick',l,b,r,b+6);
    }
    for(const [l,r] of [[76,122],[184,225],[270,315]])box('lava',l,16,r,48);
    run=true;v.spawn_runner(24,88);
  }
  if(name==='pins'){
    slab(4,4,w-4,15);
    for(let i=0;i<3;i++)for(let x=i%2?80:40;x<w-24;x+=80)dot('rock',x,43+i*41,10);
    ['water','sand','orange juice','snow','purple sea'].forEach((m,i)=>dot(m,40+i*80,185,32));
  }
  if(name==='bounce'){
    slab(4,4,w-4,12);box('water',4,12,w-4,44);
    box('water',4,44,66,108);box('water',w-66,44,w-4,108);
    for(let i=0;i<5;i++)v.spawn_blob_shape(76+46*i,109+26*Math.sin(i*4),2,1,0);
  }
  if(name==='swirl'){
    slab(4,4,w-4,16);box('water',4,16,w-4,58);
    dot('purple sea',103,153,65);dot('orange juice',w-103,153,65);
  }
  let peak=0;
  for(let t=0;t<=end;t++){
    let input=[0,0,false,false,0,0,0,0];
    const pour=(m,x,y,width,angle,pressure)=>{input=[x,y,true,false,width,ids[m],angle,pressure];};
    if(name==='leap'){
      v.runner_swim(t>=25&&t<50);v.runner_input(t<67?1:0,t===25,false,238,44+22*Math.cos(t*.055),t>=42&&t<152,5);
    }
    if(name==='race'){
      v.runner_swim(true);v.runner_input(t<165?1:0,[22,77,125].includes(t),false,365,88,false,5);
    }
    if(name==='kiln')pour('lava',mid,4,29,.35*Math.sin(t*.045),16000);
    if(name==='swirl')pour('water',mid,12,18,.72*Math.sin(t*.044),30000);
    v.sense();v.step(...input);
    const start=performance.now();await queue.onSubmittedWorkDone();
    peak=Math.max(peak,v.particles());
    if(v.failed()||v.substeps()>=v.substep_cap()||!(Math.max(v.vmax(),v.body_speed())<35)||performance.now()-start>1600)throw Error('unsafe tick '+t);
    if(run&&t%36===0)console.log('take '+t,Array.from(v.runner_state().slice(0,6)).map(Math.round).join(' '));
    if(t%every)continue;
    v.present();bg.refract(v,0,0,w,h);play.draw();
    g.save();g.translate(-8,height+8-h);bg.under(g,w,h);g.drawImage(c,0,0);g.drawImage(layer,0,0);g.restore();
    await window.save(t,f.toDataURL());
  }
  return peak;
}
