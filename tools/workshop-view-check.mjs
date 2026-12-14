// Actual placement controls and two pictures of exactly the same paused lighting scene.
import {createRequire} from 'node:module';
import assert from 'node:assert/strict';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const base=process.argv[2], output=process.argv[3];
const page=await browser.newPage({ignoreHTTPSErrors:true,viewport:{width:1280,height:800}});
const errors=[];
page.on('pageerror',e=>errors.push(e.message));
page.on('console',m=>{if(/rust panic|While (validating|calling) \[|\[Invalid |device lost/i.test(m.text()))errors.push(m.text().slice(0,300));});
const shot=async n=>{if(output)await page.screenshot({path:output+'-'+n+'.png'});};
try{
  await page.goto(new URL('?start=empty&quality=low&backdrop=city',base).href);
  await page.waitForFunction(()=>globalThis.jpDebug?.view()?.runner_state,{},{timeout:9000});
  const skip=page.getByRole('button',{name:/skip tour|play now/i});
  if(await skip.isVisible())await skip.click();
  const got=page.locator('#intro-card').getByRole('button',{name:'got it'});
  if(await got.isVisible())await got.click();
  await page.addStyleTag({content:'#hint-win,#pause-sign:not(.guard){visibility:hidden}'});
  await page.locator('#m-blob').click();
  const b=await page.locator('.pane canvas:not(.over)').boundingBox();
  const place=async(kind,x,y)=>{
    await page.locator('#blob-options [data-entity-kind]').selectOption(kind);
    await page.mouse.click(b.x+b.width*x,b.y+b.height*y);
  };
  await place('player',.5,.45);
  await page.waitForFunction(()=>jpDebug.view().runner_state()[9]===1,null,{timeout:4000});
  const x=await page.evaluate(()=>jpDebug.view().runner_state()[0]);
  await page.keyboard.down('d');
  await page.waitForFunction(x=>jpDebug.view().runner_state()[0]>x+7,x,{timeout:3000});
  await page.keyboard.up('d');
  await page.keyboard.press('2');
  await page.waitForTimeout(100);
  await page.mouse.click(b.x+b.width*.8,b.y+b.height*.4);
  await page.waitForFunction(()=>jpDebug.view().runner_state()[11]===2,null,{timeout:1500});
  await page.waitForTimeout(100);
  await shot('player');
  await page.keyboard.press('Escape');
  await place('hammer',.68,.40);
  await place('catapult',.46,.70);
  await page.waitForFunction(()=>jpDebug.view().mounts().length===28,null,{timeout:2500});
  await page.locator('#launch').click({timeout:3000});
  await page.waitForTimeout(240);
  await shot('machines');
  await page.locator('#pause').click();
  const scene=await page.evaluate(()=>{
    const v=jpDebug.view(), ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
    v.reset();
    const c=document.querySelector('.workshop'),w=c.width,h=c.height;
    const x=Math.round(w*.62), y=Math.round(h*.46);
    v.paint(ids.concrete,x-115,y-12,x+115,y);
    v.paint(ids.concrete,x+23,y,x+29,y+64);
    v.paint(ids.wood,x-90,y+34,x+8,y+39);
    v.paint(ids.rock,x-62,y,x-50,y+34);
    v.paint(ids.lava,x-24,y,x+20,y+19);
    v.paint(ids.water,x+29,y,x+105,y+14);
    v.spawn_gelatin_sized(x+74,y+61,ids.lava,0);
    v.step(0,0,false,false,0,0,0,0);v.present();
    return {x,y,w,h};
  });
  await page.mouse.move(0,0);
  await page.waitForTimeout(200);
  // Measure the same air pixels on the composited canvas. Compare across
  // the concrete divider and over the top of the sealed chamber.
  const measure=async()=>page.evaluate(async({image,scene,b})=>{
    const bytes=Uint8Array.from(atob(image),c=>c.charCodeAt(0));
    const bmp=await createImageBitmap(new Blob([bytes],{type:'image/png'}));
    const ctx=new OffscreenCanvas(bmp.width,bmp.height).getContext('2d');
    ctx.drawImage(bmp,0,0);
    const red=(dx,dy)=>{
      const x=b.x+(scene.x+dx)*b.width/scene.w;
      const y=b.y+b.height-(scene.y+dy)*b.height/scene.h;
      const data=ctx.getImageData(x-3,y-3,7,7).data;
      return data.filter((_,i)=>i%4===0).reduce((a,v)=>a+v,0)/49;
    };
    return [red(0,24),red(36,22),red(74,90),red(0,102)];
  },{image:(await page.screenshot()).toString('base64'),scene,b});
  const lit=await measure();
  await shot('lit');
  await page.locator('#work-light').click({timeout:2500});
  await page.waitForTimeout(150);
  await shot('off');
  const off=await measure();
  const delta=lit.map((a,i)=>Math.round(a-off[i]));
  console.log('Air red channel gain, pool / behind wall / sealed lava / far',delta);
  assert.ok(delta[0]>20 && delta[1]<delta[0]*0.4 && delta[2]>12 && Math.abs(delta[3])<5);
  assert.deepEqual(errors,[]);
  console.log('Player, keyboard control, slot selection, hammer, catapult and lighting passed');
}finally{
  if(errors.length)console.log(errors.slice(0,3));
  await browser.close();
}
