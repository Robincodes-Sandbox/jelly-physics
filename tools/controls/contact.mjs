// Instrument actual frames, damage, the audio graph and the rendered layer around an encounter.
import {createRequire} from 'node:module';
import {writeFile} from 'node:fs/promises';
import assert from 'node:assert/strict';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [base,tag]=process.argv.slice(2);
const size={width:1440,height:900};
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const page=await browser.newPage({viewport:size,ignoreHTTPSErrors:true,recordVideo:{dir:'target',size}});
const stem='docs/controls/shots/'+tag+'-fight',errors=[];
page.on('pageerror',e=>errors.push(e.message));
try{
  await page.addInitScript(()=>{
    window.sounds=[];
    const start=OscillatorNode.prototype.start;
    OscillatorNode.prototype.start=function(...args){sounds.push([performance.now(),this.context.state,this.frequency.value]);return start.apply(this,args);};
  });
  await page.goto(new URL('?quality=low&setup=@workshop',base).href);
  const skip=page.getByRole('button',{name:/skip tour|play now/i});
  if(await skip.isVisible())await skip.click();
  await page.waitForFunction(()=>window.jpDebug?.view()?.runner_state()[9]);
  const [x,y]=await page.evaluate(()=>{
    const v=jpDebug.view(),r=v.runner_state(),a=v.robot_state(),c=document.querySelector('canvas.workshop'),b=c.getBoundingClientRect();
    const {jp,h}=jpDebug.cpu(),ox=jp.jp_view_x0(h),oy=jp.jp_view_y0(h);
    const target=Array.from({length:a.length/8},(_,i)=>a.slice(i*8,i*8+8)).find(q=>q[1]===0&&q[2]>r[0]);
    const input=v.runner_input.bind(v);
    let last=[];
    v.runner_input=(...args)=>{last=args;input(...args);};
    window.recording={target:target[0],rows:[],fields:'ms tick x y vx vy hp bots left top input speed steps limit cues'};
    const ctx=c.getContext('2d');
    function log(){
      if(v.failed()||v.substeps()>=v.substep_cap()||v.vmax()>35)throw Error('guard');
      const a=v.runner_state(),b=c.getBoundingClientRect(),p=ctx.getImageData(0,0,c.width,c.height).data;
      const cues=[0,0,0,0];
      for(let i=0;i<p.length;i+=4){
        if(p[i]===255&&p[i+1]===218&&p[i+2]===109)cues[0]++;
        if(p[i]===255&&p[i+1]===97&&p[i+2]===113)cues[1]++;
        if(p[i]===255&&p[i+1]===144&&p[i+2]===84)cues[3]++;
        if(p[i]===207&&p[i+1]===186&&p[i+2]===147)cues[2]++;
      }
      recording.rows.push([+performance.now().toFixed(2),v.ticks(),...a.slice(0,4),a[5],[...v.robot_state()],b.x,b.y,last,v.vmax(),v.substeps(),v.substep_cap(),cues]);
      if(!recording.end)requestAnimationFrame(log);
    }
    requestAnimationFrame(log);
    return [b.x+(target[2]-ox)*b.width/c.width,b.bottom-(target[3]+10-oy)*b.height/c.height];
  });
  const wait=t=>page.evaluate(n=>new Promise((resolve,reject)=>{
    const v=jpDebug.view(),start=v.ticks(),ms=performance.now();
    function next(){
      if(performance.now()-ms>7000)reject(Error('stalled'));
      else if(v.ticks()-start>=n)resolve();
      else requestAnimationFrame(next);
    }
    next();
  }),t);
  const save=k=>page.screenshot({path:stem+'-'+k+'.png'});
  await page.keyboard.press('4');
  await page.mouse.move(x,y);
  await wait(5);
  await page.mouse.down();await wait(3);await save('hit');
  await wait(17);await page.mouse.up();await save('after');
  await page.evaluate(()=>{
    const v=jpDebug.view(),a=v.runner_state();
    if(v.spawn_runner(a[0],a[1]+98)==null)throw Error('drop placement');
  });
  await page.waitForFunction(()=>jpDebug.view().runner_state()[9]);
  await save('landing');
  await wait(165);await save('patrol');
  const result=await page.evaluate(()=>{recording.end=true;return {...recording,sounds};});
  assert.deepEqual(errors,[]);
  await writeFile('docs/controls/data/'+tag+'-fight.json',JSON.stringify(result)+'\n');
  console.log(tag,result.rows.length,result.sounds.length,result.rows.at(-1)[6]);
}finally{
  await page.close();await page.video().saveAs(stem+'.webm');await browser.close();
}
