// Chromium touch emulation. Record pointer identity as well as game input.
import {createRequire} from 'node:module';
import {writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [base,tag,mode,firstUp='both',firstDown='move']=process.argv.slice(2);
assert.ok(['move','hose','both'].includes(firstUp)&&['move','hose'].includes(firstDown));
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const size={width:390,height:844}, stem='docs/controls/shots/'+tag+'-two-fingers';
const page=await browser.newPage({viewport:size,deviceScaleFactor:1,isMobile:true,hasTouch:true,ignoreHTTPSErrors:true,recordVideo:{dir:'target',size}});
const errors=[];
page.on('pageerror',e=>errors.push(e.message));
try {
  await page.goto(new URL('?quality=low&setup=@workshop',base).href);
  await page.waitForFunction(()=>window.jpDebug?.view()?.runner_state().length);
  const skip=page.getByRole('button',{name:/skip tour|play now/i});
  if(await skip.isVisible())await skip.click();
  if(mode==='follow'&&await page.locator('#follow-camera').count()){
    await page.locator('#play-help').tap();
    await page.locator('#follow-camera').tap();
  }
  if(await page.locator('#slot-pick').isVisible())await page.locator('#slot-pick').tap();
  await page.locator('#slots button').nth(4).tap();
  const right=await page.locator('[data-motion=KeyD]').boundingBox();
  const cd=await page.context().newCDPSession(page);
  const touch=(type,touchPoints)=>cd.send('Input.dispatchTouchEvent',{type,touchPoints});
  const key={x:right.x+right.width/2,y:right.y+right.height/2,id:1};
  const finger={x:325,y:360,id:2};
  await page.evaluate(()=>{
    const v=jpDebug.view(),input=v.runner_input.bind(v);
    window.rows=[];
    window.contacts=[];
    for(const event of ['pointerdown','pointerup','pointercancel','lostpointercapture']){
      document.addEventListener(event,e=>{
        if(e.pointerType!=='touch')return;
        const role=e.target.closest?.('[data-motion]')?'move':e.target.tagName==='CANVAS'?'hose':'other';
        contacts.push([v.ticks(),event,e.pointerId,role,e.isTrusted]);
      },true);
    }
    v.runner_input=(...args)=>{
      const a=v.runner_state();
      if(v.failed()||v.substeps()>=v.substep_cap()||Math.max(v.vmax(),v.body_speed())>=35)throw Error('unsafe');
      if(rows.at(-1)?.[0]!==v.ticks())rows.push([v.ticks(),...a.slice(0,4),...args,v.particles()]);
      input(...args);
    };
  });
  const wait=async n=>page.evaluate(n=>new Promise((resolve,reject)=>{
    const v=jpDebug.view(),start=v.ticks(),ms=performance.now();
    function go(){
      if(v.ticks()>=start+n)resolve();
      else if(performance.now()-ms>6000)reject(Error('touch replay stalled'));
      else requestAnimationFrame(go);
    }
    go();
  }),n);
  const active=firstDown==='move'?[key,finger]:[finger,key];
  await touch('touchStart',active.slice(0,1));
  await wait(6);
  await touch('touchStart',active);
  await wait(10);
  await page.screenshot({path:stem+'-held.png'});
  finger.y=225;
  await touch('touchMove',active);
  await wait(10);
  await page.screenshot({path:stem+'-drag.png'});
  if(firstUp==='both')await touch('touchEnd',[]);
  else{
    // A nonempty touchEnd names the lifted contact in Chromium.
    // Check the actual pointer IDs and surviving input in the recording.
    await touch('touchEnd',[firstUp==='move'?key:finger]);
    await wait(4);
    if(firstUp==='move')await touch('touchMove',[{...finger,y:345}]);
    await wait(9);
    await page.screenshot({path:stem+'-single.png'});
    await touch('touchEnd',[]);
  }
  await wait(6);
  const {frames,events}=await page.evaluate(()=>({frames:rows,events:contacts}));
  const camera=await page.locator('canvas.workshop').evaluate(c=>{
    const b=c.getBoundingClientRect(),frame=c.closest('.pane').getBoundingClientRect();
    const hud=document.querySelector('#runner-hud').getBoundingClientRect();
    const pad=document.querySelector('.touch-motion').getBoundingClientRect();
    return [b.width/frame.width,frame.top,frame.bottom,hud.bottom,pad.top];
  });
  await writeFile('docs/controls/data/'+tag+'-touch.json',JSON.stringify({fields:'tick x y vx vy axis jump duck aimX aimY trigger slot particles',frames,camera,events,firstUp,firstDown})+'\n');
  if(mode==='follow'){
    console.log('zoom, frame top and bottom, status bottom and movement top',camera);
    assert.ok(camera[1]>=camera[3]&&camera[2]<=camera[4]&&camera[2]-camera[1]>=720,'tracking remains between the phone controls');
    assert.ok(camera[0]>1.4,'follow zoom engaged');
  }
  const both=frames.filter(r=>r[5]>0&&r[10]),last=frames.at(-1);
  console.log('overlap',both.length,'last',last);
  assert.deepEqual(errors,[]);
  assert.ok(both.length>=18&&both.at(-1)[9]-both[0][9]>25&&both.at(-1)[12]>both[0][12],'move, drag and emit together');
  assert.ok(!last[5]&&!last[10],'both contacts released');
}finally{
  await page.close();
  await page.video().saveAs(stem+'.webm');
  await browser.close();
}
