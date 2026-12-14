// Real input and display frames on the unmodified Workshop page. One browser at a time.
import {createRequire} from 'node:module';
import {mkdir,writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [base,phase='C0',...only]=process.argv.slice(2);
const dir='docs/controls', shots=dir+'/shots';
await mkdir(shots,{recursive:true});
await mkdir(dir+'/data',{recursive:true});
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
try {
  for(const [device,width,height] of [['desktop',1440,900],['phone',390,844]]){
    if(only.length&&!only.includes(device))continue;
    const phone=device==='phone', tag=phase+'-'+device, size={width,height};
    const ctx=await browser.newContext({viewport:size,deviceScaleFactor:1,isMobile:phone,hasTouch:phone,
      ignoreHTTPSErrors:true,recordVideo:{dir:'target',size}});
    const page=await ctx.newPage(), errors=[];
    page.setDefaultTimeout(12000);
    page.on('pageerror',e=>errors.push(e.message));
    page.on('console',e=>{if(/rust panic|device lost|While validating|\[Invalid /.test(e.text()))errors.push(e.text().slice(0,160));});
    await page.addInitScript(()=>{addEventListener('keydown',e=>window.record?.events.push([performance.now(),'down',e.code]),true);});
    await page.route('**/notes/setups.php',r=>r.fulfill({contentType:'text/plain',body:'local fixture'}));
    const client=await ctx.newCDPSession(page);
    const touch=(type,pts)=>client.send('Input.dispatchTouchEvent',{type,touchPoints:pts.map(([x,y],id)=>({x,y,id}))});
    const save=async n=>{
      // Sample the rendered artwork outside the timed window. Look for opaque cue colours only.
      await page.evaluate(n=>{
        const c=document.querySelector('canvas.workshop');
        const a=c.getContext('2d').getImageData(0,0,c.width,c.height).data;
        let on=0,hit=0,amber=0;
        for(let i=0;i<a.length;i+=4){
          if(a[i+3]!==255)continue;
          if(a[i]===96&&a[i+1]===246&&a[i+2]===230)on++;
          if(a[i]===255&&a[i+1]===203&&a[i+2]===72){on++;amber++;}
          if(a[i]===255&&a[i+1]===144&&a[i+2]===84)hit++;
        }
        (record.pixels??={})[n]={on,hit,amber};
      },n);
      await page.screenshot({path:shots+'/'+tag+'-'+n+'.png',animations:'disabled'});
    };
    const mark=label=>page.evaluate(l=>window.record.mark(l),label);
    const wait=t=>page.evaluate(n=>new Promise((resolve,reject)=>{
      const v=jpDebug.view(), start=v.ticks(), time=performance.now();
      function poll(){if(v.ticks()-start>=n)return resolve();
        if(performance.now()-time>5500||v.failed())return reject(Error('stalled '+v.ticks()+' '+v.failed()));
        requestAnimationFrame(poll);}
      poll();
    }),t);
    const centre=async sel=>{
      const b=await page.locator(sel).boundingBox();assert.ok(b,sel);
      return [b.x+b.width/2,b.y+b.height/2];
    };
    try{
      await page.goto(new URL('?quality=low&setup=@workshop',base).href);
      await page.waitForFunction(()=>window.jpDebug?.view()?.runner_state().length);
      const skip=page.getByRole('button',{name:/skip tour|play now/i});
      if(await skip.isVisible())await skip.click();
      await page.waitForFunction(()=>jpDebug.view().runner_state()[9]);
      await page.evaluate(instrument);
      await save('start');
      const right=phone?await centre('[data-motion=KeyD]'):null;
      const jump=phone?await centre('[data-motion=KeyW]'):null;
      await mark('right');
      if(phone)await touch('touchStart',[right]);else await page.keyboard.down('d');
      await wait(12);await save('run');
      if(phone)await touch('touchEnd',[]);else await page.keyboard.up('d');
      await mark('jump');
      if(phone)await touch('touchStart',[jump]);else await page.keyboard.down('Space');
      await wait(10);await save('air');
      if(phone)await touch('touchEnd',[]);else await page.keyboard.up('Space');
      await wait(32);
      await mark('contact');
      const pick=async n=>{
        if(!phone)return page.keyboard.press(String(n));
        if(await page.locator('#slot-pick').isVisible())await page.locator('#slot-pick').tap();
        await page.locator('#slots button').nth(n-1).tap();
      };
      await pick(4);
      const aim=await page.evaluate(()=>{
        const v=jpDebug.view(), r=v.runner_state(), bots=v.robot_state(), a=document.querySelector('canvas.workshop'), b=a.getBoundingClientRect();
        const candidates=[];
        for(let i=0;i<bots.length;i+=8)if(!bots[i+1])candidates.push([bots[i+2],bots[i+3]]);
        const [x,y]=candidates.sort((l,h)=>Math.abs(l[0]-r[0])-Math.abs(h[0]-r[0]))[0]??[r[0]+35,r[1]];
        return [b.left+x*b.width/a.width,b.bottom-(y+10)*b.height/a.height];
      });
      if(phone)await touch('touchStart',[aim]);else{await page.mouse.move(...aim);await page.mouse.down();}
      await wait(4);await save('contact');await wait(15);
      if(phone)await touch('touchEnd',[]);else await page.mouse.up();
      await pick(5);await page.locator('#hose-strength').waitFor();
      if(phone){
        const box=await page.locator('#hose-strength').boundingBox();
        await page.touchscreen.tap(box.x+box.width-2,box.y+box.height/2);
      }else{await page.locator('#hose-strength').press('End');await page.locator('#hose-strength').blur();}
      await wait(2);await save('pressure');
      assert.equal(await page.locator('#hose-strength').inputValue(),'120');
      const point=[width*.82,height*.39];
      if(phone)await touch('touchStart',[point]);else{await page.mouse.move(...point);await page.mouse.down();}
      await mark('jet');await wait(12);await save('jet');
      await mark('timed');await wait(70);await mark('end');
      await save('sustained');
      if(phone)await touch('touchEnd',[]);else await page.mouse.up();
      await wait(10);await save('released');
      const data=await page.evaluate(()=>window.record);
      await writeFile(dir+'/data/'+tag+'.json',JSON.stringify(data)+'\n');
      const frames=data.frames.filter(r=>r[0]>=data.times.timed&&r[0]<data.times.end);
      assert.ok(frames.length>8 && frames.every(r=>r[10]<r[11]&&r[12]<35),'motion guard');
      console.log(tag,data.frames.length,'frames',frames.length,'loaded',errors);
      assert.deepEqual(errors,[]);
    }finally{
      await ctx.close();
      await page.video().saveAs(shots+'/'+tag+'.webm');
    }
  }
}finally{await browser.close();}

function instrument(){
  const v=jpDebug.view(), canvas=document.querySelector('canvas.workshop');
  const now=()=>Math.round(performance.now()*10)/10;
  const data=window.record={frames:[],events:[],times:{},camera:[canvas.width,canvas.height],mark(k){this.times[k]=now();},
    fields:'ms tick x y vx vy hp grounded slot particles substeps cap peak pressure angle kick camX camY bots input',
    hints:document.querySelector('#runner-hud').innerText,audio:document.querySelectorAll('audio').length};
  for(const t of ['keydown','keyup','pointerdown','pointerup','pointercancel','lostpointercapture']){
    addEventListener(t,e=>data.events.push([now(),t,e.code??e.pointerType,e.clientX,e.clientY,e.target.dataset?.motion??e.target.id]),true);
  }
  const source=v.runner_input.bind(v);
  let last=[];
  v.runner_input=(...a)=>{last=a;return source(...a);};
  function log(){
    const a=v.runner_state(),b=canvas.getBoundingClientRect();
    if(!a.length||v.failed())throw Error('runner lost or device error');
    const row=[now(),v.ticks(),a[0],a[1],a[2],a[3],a[5],a[9],a[11],v.particles(),v.substeps(),v.substep_cap(),
      Math.max(v.body_speed(),v.vmax()),a[22],a[18],a[19],b.x,b.y,[...v.robot_state()],last];
    data.frames.push(row);
    if(row[10]>=row[11]||row[12]>35)throw Error('motion guard');
    requestAnimationFrame(log);
  }
  requestAnimationFrame(log);
}
