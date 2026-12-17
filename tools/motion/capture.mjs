import {chromium} from 'playwright';
import {mkdir,writeFile} from 'node:fs/promises';
import {analyse,comfort} from './metrics.mjs';

const [base,out,version='before',selection='60,144,uneven,30',length='640',quality='high']=process.argv.slice(2);
const timings=selection.split(','),count=Number(length);
const b=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
await mkdir(out,{recursive:true});
function install({mode,shots}){
  const by=id=>document.getElementById(id);
  const raf=requestAnimationFrame.bind(window);
  window.requestAnimationFrame=f=>f.name==='run'?(window.paint=f,1):raf(f);
  const step=1000/60,frames=[],width=1024,height=576;
  const frameW=320,frameH=180;
  const atlas=Object.assign(document.createElement('canvas'),{width:frameW,height:frameH*5});
  const g=atlas.getContext('2d');
  const img=Object.assign(document.createElement('canvas'),{width:768,height:432});
  const store=img.getContext('2d');
  const phase=t=>t<110?'walk':t<162?'sprint':t<199?'stop':t<275?'turn':t<334?'jump':t<431?'fall':t<505?'grenade':t<570?'gravel':'water';
  const view={key:487,spawn:[202,246],arches:[{x:288,half:70,level:144}],
    beds:[{x:4,end:496,base:4,top:246},{x:496,end:764,base:4,top:64}]};
  let last,prior=0;
  window.motionLab={step:0,world:view,frames,phase,
    input(t){
      const axis=t<10?0:t<110?.55:t<162?1:t<199?0:t<245?-1:t<370?1:0;
      const fire=t===435||t===540||t>=570;
      return {axis,jump:t===278,swim:t>=278&&t<302,aim:t>=431?[760,56]:[axis<0?0:768,270],
        fire,pressed:t===435||t===540||t===570,slot:t<431?1:t<505?3:t<570?7:8};
    },
    frame({now,dt,steps,ticks,alpha,player:a,cam,stage,engine,field,fx,drawn,layers,actors,renderTime,objects,drawTick,shake,overlay}){
      const start=performance.now();
      const r=stage.getBoundingClientRect(),q=by('layer').getBoundingClientRect();
      const sx=q.width/768,sy=q.height/432,ox=q.left-r.left,oy=q.bottom-r.top;
      const x=drawn?.[0]??Math.round(a[0]),y=drawn?.[1]??Math.round(a[1]);
      const sky=by('sky'),sw=sky.width,k=width/sw,L=cam.left;
      const pos=layers??{sun:[(Math.round(sw*.68-L*.07))*k,132],clouds:[Math.floor(-L*.14)*k,0],
        ridge:[-Math.round(L*.38)*k,0],far:[-Math.floor(L*.2)*k,0],near:[-Math.floor(L*.42)*k,0],
        glow:[Math.round(-L*.57)*k,0],arches:[Math.round(-L)*k,height+cam.bottom*height/cam.rise],
        beams:[Math.floor(-L)*k,height+cam.bottom*height/cam.rise]};
      const list=engine.objects(),entities=[];
      const push=(id,u,v,dx,dy,frame)=>entities.push({id,sim:[u,v],draw:[dx,dy],screen:[ox+dx*sx,oy-dy*sy],frame});
      push('player',a[0],a[1],x,y,drawn?.[4]??a[4]);
      push('grip',a[14],a[15],drawn?.[14]??Math.round(a[14]),drawn?.[15]??Math.round(a[15]));
      push('muzzle',a[16],a[17],drawn?.[16]??a[16],drawn?.[17]??a[17]);
      for(let i=0;i<list.length;i+=10){
        const z=objects??list;
        push('shot '+list[i],list[i+2],list[i+3],z[i+2],z[i+3],list[i+1]);
      }
      const parts=engine.copy(),flow=[];
      let energy=0,peak=0,rest=0;
      for(let i=0;i<parts.length;i+=5){
        const v=parts[i+2],w=parts[i+3],speed=Math.hypot(v,w);
        energy+=speed*speed;peak=Math.max(peak,speed);rest+=speed<.01;
        if((i/5)%Math.max(1,Math.ceil(parts.length/240))===0){
          flow.push([ox+parts[i]*sx,oy-parts[i+1]*sy,v*sx/.0375,-w*sy/.0375,parts[i+4]]);
        }
      }
      let alphaBounds;
      if(actors){
        const [cx,cy]=entities[0].screen;
        const left=Math.floor(cx-13*sx-3),top=Math.floor(cy-36*sy-3);
        const w=Math.ceil(26*sx+6),h=Math.ceil(36*sy+6);
        const rgba=actors.getContext('2d').getImageData(left,top,w,h).data;
        let u=w,v=h,r=0,b=0,n=0;
        for(let j=0;j<h;j++)for(let i=0;i<w;i++)if(rgba[(j*w+i)*4+3]>128){
          u=Math.min(u,i);v=Math.min(v,j);r=Math.max(r,i);b=Math.max(b,j);n++;
        }
        alphaBounds=[left+u,top+v,left+r,top+b,n];
      }
      const status=by('health').getBoundingClientRect();
      const entry={time:now,dt,steps,ticks,alpha,step:motionLab.step,tick:engine.read().tick,
        phase:phase(Math.max(0,motionLab.step-1)),drawTick:drawTick??engine.read().tick,raw:cam.raw,
        smooth:[cam.left+cam.span/2,cam.bottom+cam.rise/2,cam.zoom],
        camera:[(width/2-ox)/sx,(oy-height/2)/sy,sy/4],transform:[ox,oy,sx,sy],
        layers:{...pos,ground:[ox,oy],hud:[status.left,status.top]},entities,flow,
        particles:parts.length/5,speed:peak,meanV2:parts.length?energy*5/parts.length:0,still:parts.length?rest*5/parts.length:0,
        pose:a[4],cooldown:parseFloat(document.querySelector('nav button[aria-pressed=true]')?.style.getPropertyValue('--wait'))||0,
        elapsed:start-prior,shake,renderTime,alphaBounds};
      prior=start;
      if(shots&&motionLab.step>=0){
        if(ticks||!last||overlay?.fresh){store.clearRect(0,0,768,432);store.drawImage(field,0,0);last=true}
        g.resetTransform();g.clearRect(0,0,atlas.width,atlas.height);
        for(const [j,source] of [sky,img,fx,actors,overlay?.canvas].entries()){
          if(!source)continue;
          g.save();g.translate(0,j*frameH);g.beginPath();g.rect(0,0,frameW,frameH);g.clip();
          g.scale(frameW/width,frameH/height);
          if(j===1||j===2)g.drawImage(source,ox,oy-q.height,q.width,q.height);
          else g.drawImage(source,0,0,width,height);
          g.restore();
        }
        entry.image=atlas.toDataURL('image/webp',.78).split(',')[1];
      }
      frames.push(entry);
    }};
  window.runLab=async n=>{
    const beat=[5,9,31,8,22,6,27,12,15,15];
    let now=0,i=0;
    do{
      const f=window.paint;
      window.paint=null;
      f(now);
      while(!window.paint){
        const fail=by('message');
        if(fail&&!fail.hidden)throw Error(fail.textContent);
        await new Promise(r=>setTimeout(r,1));
      }
      now=mode==='uneven'?now+beat[i++%beat.length]:++i*1000/Number(mode)+.002;
    }while(motionLab.step<n);
    return frames;
  };
}
try{
  for(const mode of timings){
    const page=await b.newPage({viewport:{width:1024,height:722}});
    const errors=[];
    page.on('pageerror',e=>errors.push(e.message));
    page.on('console',m=>{if(m.type()==='error'||/While validating|Invalid Shader/.test(m.text()))errors.push(m.text().slice(0,180))});
    const shots=mode==='144'&&quality==='high';
    await page.addInitScript(install,{mode,shots});
    await page.goto(base+'?record&quality='+quality);
    await page.waitForFunction(()=>window.paint!=null,null,{timeout:20000});
    const frames=await page.evaluate(n=>runLab(n),count);
    if(errors.length)throw Error(errors.join('\n'));
    const key=version+'-'+quality+'-'+mode;
    const images=[];
    for(const f of frames){
      if(f.image){f.img=images.length;images.push([f.step,f.image])}
      delete f.image;
    }
    const data={version,mode,quality,width:1024,height:576,frames};
    data.metrics=[...analyse(data),...comfort(data)];
    await writeFile(out+'/'+key+'.json',JSON.stringify(data,(_,v)=>typeof v==='number'?Math.round(v*1e6)/1e6:v)+'\n');
    if(shots)await writeFile(out+'/'+key+'-images.json',JSON.stringify(images.map(a=>a[1]))+'\n');
    console.log(key,frames.length,images.length,data.metrics.filter(m=>!m.pass));
    await page.close();
  }
}finally{await b.close()}
