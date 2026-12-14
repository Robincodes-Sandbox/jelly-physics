// The real player HUD and the rendered attachment, including a change of facing mid-stride.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [base,output]=process.argv.slice(2);
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const page=await browser.newPage({ignoreHTTPSErrors:true,viewport:{width:1280,height:800}});
const errors=[];
page.on('pageerror',e=>errors.push(e.message));
page.on('console',m=>{if(/rust panic|While (validating|calling) \[|\[Invalid |device lost|webgpu failed/i.test(m.text()))errors.push(m.text().slice(0,200));});
const wait=(f,arg)=>page.waitForFunction(f,arg,{timeout:12000});
const picture=async name=>{
  if(output) await page.screenshot({path:output+'-'+name+'.png',clip:{x:474,y:323,width:332,height:266}});
};
try{
  await page.goto(new URL('?quality=low&setup=@workshop',base).href);
  await wait(()=>globalThis.jpDebug?.view()?.runner_state()[9]);
  const skip=page.getByRole('button',{name:/skip tour|play now/i});
  if(await skip.isVisible())await skip.click();
  await page.addStyleTag({content:'#hint-win,#pause-sign:not(.guard){visibility:hidden}'});
  const target=async (slot,x,y)=>{
    await page.mouse.move(x,y);
    await page.keyboard.press(String(slot));
    await wait(([slot,side])=>{
      const a=jpDebug.view().runner_state();
      return a[11]===slot && (a[4]>=6)===side && a[20] && (a[16]<a[14])===side;
    },[slot,x<640]);
    if(!output)return;
    await page.waitForTimeout(80);
    await picture('slot'+slot);
  };
  await target(1,984,451);
  await target(2,182,300);
  await target(3,1150,290);
  await page.mouse.click(1150,290);
  await wait(()=>jpDebug.view().runner_ledger_v1()[0]>0);
  await wait(()=>JSON.parse(jpDebug.view().explosives_stats()).player_blasts===1);
  const result=await page.evaluate(()=>{
    const v=jpDebug.view();
    return {stats:JSON.parse(v.explosives_stats()),ledger:[...v.runner_ledger_v1()],fail:v.failed(),slots:document.querySelectorAll('#slots button.on').length};
  });
  assert.equal(result.slots,1);
  assert.equal(result.ledger[0],result.ledger[1]);
  assert.equal(result.ledger[2]+result.ledger[3],0);
  assert.ok(!result.fail);
  assert.deepEqual(errors,[]);
  console.log('Mirrored grips, real input, burst and projectile ledger passed',result);
} catch(e) {
  console.log(errors,await page.evaluate(()=>[...globalThis.jpDebug?.view()?.runner_state()??[]]));
  if(output)await page.screenshot({path:output+'-failed.png'});
  throw e;
} finally {await browser.close();}
