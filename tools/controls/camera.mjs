import {checkCamera} from './camera-check.mjs';
// Real Workshop input. The existing screen map and the rendered overlay must agree during tracking.
import {createRequire} from 'node:module';
import {writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [base,tag]=process.argv.slice(2);
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const failures=[];
try{
  for(const reduced of [false,true]){
    const mode=reduced?'reduced':'follow',size={width:1200,height:750},stem='docs/controls/shots/'+tag+'-'+mode;
    const page=await browser.newPage({viewport:size,deviceScaleFactor:1,ignoreHTTPSErrors:true,reducedMotion:reduced?'reduce':'no-preference',recordVideo:{dir:'target',size}});
    page.on('pageerror',e=>failures.push(e.message));
    try{
      await page.goto(new URL('?quality=low&setup=@workshop',base).href);
      await page.waitForFunction(()=>window.jpDebug?.view()?.runner_state()[9]);
      const skip=page.getByRole('button',{name:/skip tour|play now/i});
      if(await skip.isVisible())await skip.click();
      const save=name=>page.screenshot({path:stem+'-'+name+'.png'});
      const wait=n=>page.evaluate(n=>new Promise((resolve,reject)=>{
        const v=jpDebug.view(),start=v.ticks(),time=performance.now();
        function poll(){
          if(v.failed()||performance.now()-time>5500)return reject(Error('stalled'));
          if(v.ticks()>=start+n)return resolve();
          requestAnimationFrame(poll);
        }
        poll();
      }),n);
      const over=page.locator('canvas.workshop'),start=await over.boundingBox();
      const follow=page.locator('#follow-camera');
      if(await follow.count()){
        await page.locator('#play-help').click();
        await follow.click();
      }
      await wait(4);
      // Face each way without walking. A velocity-only camera cannot pass this.
      const facing=[];
      for(const mouseX of [860,340,860]){
        await page.mouse.move(mouseX,370);
        await wait(25);
        facing.push(await page.evaluate(()=>{
          const v=jpDebug.view(),a=v.runner_state(),c=document.querySelector('canvas.workshop');
          const rect=c.getBoundingClientRect(),frame=c.closest('.pane').getBoundingClientRect();
          const {jp,h}=jpDebug.cpu();
          const px=rect.width/c.width;
          return [v.ticks(),a[0],a[2],a[4],(frame.x+frame.width/2-rect.x)/px+jp.jp_view_x0(h)-a[0]];
        }));
        await save(mouseX===340?'left':'right');
      }
      // Restart after the idle turns. Otherwise the walkers arrive during
      // the jump and the two recordings show different collision responses.
      await page.reload();
      await page.waitForFunction(()=>window.jpDebug?.view()?.runner_state()[9]);
      if(await follow.count()){
        await page.locator('#play-help').click();
        await follow.click();
      }
      await wait(4);
      // Measure actual damage before the movement replay, while the player is inside the deadzone.
      const bot=await page.evaluate(()=>{
        const v=jpDebug.view(),r=v.runner_state(),a=v.robot_state(),c=document.querySelector('canvas.workshop'),b=c.getBoundingClientRect();
        const {jp,h}=jpDebug.cpu(),ox=jp.jp_view_x0(h),oy=jp.jp_view_y0(h);
        const choices=[];
        for(let i=0;i<a.length;i+=8)if(!a[i+1])choices.push([a[i+2],a[i+3]]);
        const [x,y]=choices.find(p=>p[0]>r[0])??choices[0];
        return [b.x+(x-ox)*b.width/c.width,b.bottom-(y+10-oy)*b.height/c.height];
      });
      await page.keyboard.press('4');
      await page.mouse.move(...bot);
      await page.evaluate(()=>{
        const v=jpDebug.view(),c=document.querySelector('canvas.workshop'),start=v.ticks();
        window.pulse=[];
        function sample(){
          pulse.push([v.ticks(),c.getBoundingClientRect().x,[...v.robot_state()],...v.runner_state().slice(0,4)]);
          if(v.ticks()-start<19)requestAnimationFrame(sample);
        }
        sample();
      });
      await page.mouse.down();
      await wait(5);
      await page.mouse.up();
      await wait(18);
      const pulse=await page.evaluate(()=>window.pulse);
      await page.mouse.move(780,350);
      await page.evaluate(()=>{
        const v=jpDebug.view(),c=document.querySelector('canvas.workshop'),surface=document.querySelector('.view canvas:not(.over)');
        const {jp,h}=jpDebug.cpu(),x0=jp.jp_view_x0(h),y0=jp.jp_view_y0(h);
        const original=v.runner_input.bind(v);
        window.series=[];
        v.runner_input=(...input)=>{
          const a=v.runner_state(),b=c.getBoundingClientRect(),g=surface.getBoundingClientRect();
          const dx=b.width/c.width,dy=b.height/c.height;
          const err=Math.hypot(b.x-g.x,b.y-g.y,b.width-g.width,b.height-g.height);
          if(series.at(-1)?.[0]!==v.ticks())series.push([v.ticks(),...a.slice(0,4),...input,b.x,b.y,b.width,b.height,
            b.x+(input[3]-x0+.5)*dx,b.bottom-(input[4]-y0+.5)*dy,err,a[5],Math.max(v.vmax(),v.body_speed()),v.substeps(),v.substep_cap(),a[9],c.closest('.pane').getBoundingClientRect().x]);
          original(...input);
        };
      });
      await wait(9);
      await save('still');
      await page.keyboard.down('d');
      await wait(11);
      await page.keyboard.down('Space');
      await wait(16);
      await page.keyboard.up('Space');
      await save('air');
      await wait(10);
      await page.keyboard.up('d');
      await wait(62);
      await save('stop');
      const frames=await page.evaluate(()=>series);
      await page.setViewportSize({width:998,height:700});
      await wait(8);
      const resized=await over.boundingBox();
      const clip=await over.evaluate(c=>c.closest('.pane').getBoundingClientRect().width);
      await save('resize');
      await page.keyboard.press('Escape');
      await wait(4);
      const end=await over.boundingBox();
      const layout=await over.evaluate(c=>c.clientWidth);
      await save('tools');
      const data={start,resized,end,layout,clip,pulse,facing,fields:'tick x y vx vy axis jump duck aimX aimY trigger slot left top width height clientX clientY layerError health speed substeps cap grounded clipX',frames};
      await writeFile('docs/controls/data/'+tag+'-'+mode+'.json',JSON.stringify(data)+'\n');
      checkCamera(data,mode,failures);
    }finally{
      await page.close();
      await page.video().saveAs(stem+'.webm');
    }
  }
  assert.deepEqual(failures,[]);
}finally{await browser.close();}
