// Clip each live control rectangle to the visible game surface. Count overlapping pixels once.
import {createRequire} from 'node:module';
import {writeFile} from 'node:fs/promises';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [base,tag]=process.argv.slice(2);
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const results={};
try{
  for(const [device,width,height] of [['phone',390,844],['desktop',1440,900]]){
    const mobile=device==='phone',size={width,height};
    const page=await browser.newPage({viewport:size,isMobile:mobile,hasTouch:mobile,deviceScaleFactor:1,ignoreHTTPSErrors:true});
    const data=results[device]={}, prefix='docs/controls/shots/'+tag+'-'+device+'-hud-';
    const save=key=>page.screenshot({path:prefix+key+'.png',animations:'disabled'});
    const measure=async key=>{
      await page.evaluate(()=>new Promise(r=>requestAnimationFrame(()=>requestAnimationFrame(r))));
      data[key]=await page.evaluate(sample);
      console.log(device,key,data[key].covered,data[key].sizes);
      await save(key);
      if((key==='choices'||key==='help')&&data[key].sizes['slot-pick']){
        data[key].pauseFrames=await page.evaluate(async()=>{
          const a=[],v=jpDebug.view();
          for(let i=0;i<32;i++){
            await new Promise(requestAnimationFrame);
            const r=v.runner_state();
            a.push([v.ticks(),r[5],...r.slice(0,4)]);
          }
          return a;
        });
      }
    };
    await page.goto(new URL('?quality=low&setup=@workshop',base).href);
    await page.waitForFunction(()=>window.jpDebug?.view()?.runner_state().length);
    const skip=page.getByRole('button',{name:/skip tour|play now/i});
    if(mobile){
      await skip.waitFor({timeout:6000});
      data.tutorial=await page.evaluate(async()=>{
        const a=[],v=jpDebug.view(),start=performance.now();
        do{
          const r=v.runner_state();
          a.push([v.ticks(),...r.slice(0,6),v.robot_state().length]);
          if(v.failed()||v.substeps()>=v.substep_cap())throw Error('guard');
          await new Promise(requestAnimationFrame);
        }while(performance.now()-start<3700);
        return a;
      });
      await save('intro');
    }
    if(await skip.isVisible())await skip.click();
    await page.waitForFunction(()=>jpDebug.view().runner_state()[9]);
    await measure('start');
    const pick=page.locator('#slot-pick');
    if(await pick.isVisible())await pick.click();
    await measure('choices');
    await page.locator('#slots button').nth(4).click();
    await page.waitForFunction(()=>jpDebug.view().runner_state()[11]===5);
    await measure('hose');
    if(await page.locator('#play-help').isVisible()){
      await page.locator('#play-help').click();
      await measure('help');
      await page.locator('#play-help').click();
    }
    await page.locator('#play-toggle').click();
    await measure('editor');
    await page.close();
  }
  await writeFile('docs/controls/data/'+tag+'-layout.json',JSON.stringify(results)+'\n');
}finally{await browser.close();}

function sample(){
  const visible=e=>e&&e.getClientRects().length>0&&getComputedStyle(e).visibility!=='hidden';
  const rect=e=>e.getBoundingClientRect();
  const b=rect(document.querySelector('canvas.workshop'));
  const l=Math.max(0,b.left),t=Math.max(0,b.top),r=Math.min(innerWidth,b.right),bottom=Math.min(innerHeight,b.bottom);
  const width=r-l,height=bottom-t,area=width*height;
  const controls={'editor':'header > :not(.gap),#mob-bar,.win,footer > *','status':'#runner-hud','movement':'.touch-motion','choices':'#slots','help':'#play-help-panel'};
  const boxes=[],split={},sizes={};
  const union=a=>{
    const xs=[...new Set(a.flatMap(q=>[q[0],q[2]]))].sort((a,b)=>a-b);
    let n=0;
    for(let i=1;i<xs.length;i++){
      let y=-Infinity;
      for(const [x1,y1,x2,y2] of a.filter(q=>q[0]<xs[i]&&q[2]>xs[i-1]).sort((a,b)=>a[1]-b[1])){
        n+=(xs[i]-xs[i-1])*Math.max(0,y2-Math.max(y,y1));y=Math.max(y,y2);
      }
    }
    return n;
  };
  const fraction=a=>+(100*union(a)/area).toFixed(2);
  for(const [group,selector] of Object.entries(controls)){
    const parts=[];
    for(const e of document.querySelectorAll(selector)){
      if(!visible(e))continue;
      const q=rect(e),box=[Math.max(l,q.left),Math.max(t,q.top),Math.min(r,q.right),Math.min(bottom,q.bottom)];
      if(box[2]>box[0]&&box[3]>box[1])parts.push(box);
    }
    split[group]=fraction(parts);boxes.push(...parts);
  }
  for(const e of document.querySelectorAll('#runner-hud button,#runner-hud input,#runner-hud select,.touch-motion button,#slots button')){
    if(!visible(e))continue;
    const b=rect(e);sizes[e.id||e.dataset.motion||e.textContent]=[b.width,b.height,b.x,b.y];
  }
  const pause=document.querySelector('#pause');
  // The authored hot pool ends at y=20. The top strip includes the drone at y=237.
  const c=document.querySelector('canvas.workshop'),{jp,h}=jpDebug.cpu(),oy=jp.jp_view_y0(h);
  const band=(y,from=0,to=1)=>{
    const screen=b.bottom-(y-oy)*b.height/c.height;
    return screen>=t&&screen<=bottom&&!boxes.some(q=>q[1]<=screen&&q[3]>=screen&&q[0]<b.left+b.width*to&&q[2]>b.left+b.width*from);
  };
  const status=document.querySelector('#runner-hud'),text=getComputedStyle(status);
  // The standing sprite fills 36 source rows in data/runner/cells.rgba.
  const a=jpDebug.view().runner_state(),scale=b.height/c.height;
  const foot=b.bottom-(a[1]-oy)*scale,head=foot-36*scale;
  const sprite={frame:a[4],source:c.height,css:b.height,height:36*scale,head,foot,scale,
    clear:head>=t&&foot<=bottom&&!boxes.some(q=>q[1]<foot&&q[3]>head&&q[0]<b.left+(a[0]+13)*scale&&q[2]>b.left+(a[0]-13)*scale)};
  return {width,height,sprite,covered:fraction(boxes),split,sizes,pause:pause.dataset.key,
    hazardClear:band(20,.27,.73),droneClear:band(237),font:parseFloat(text.fontSize),wrap:text.flexWrap,help:document.querySelector('#play-help-panel')?.innerText,
    bar:visible(document.querySelector('header')),hose:visible(document.querySelector('#hose-strength')),tools:visible(document.querySelector('#work-player'))};
}
