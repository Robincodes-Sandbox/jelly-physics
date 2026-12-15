// Static viewer acceptance. Run with URL [flags|pressure|presets|intro].
import assert from 'node:assert/strict';
import {createRequire} from 'node:module';
import {mkdir,writeFile} from 'node:fs/promises';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const [base='http://127.0.0.1:8796/',only]=process.argv.slice(2);
const dir='docs/receipts/WORKSHOP-LIVE';
const browser=await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
const errors=[];
async function open(query='',phone=false,hide=true){
  const page=await browser.newPage({viewport:phone?{width:390,height:844}:{width:1440,height:900},isMobile:phone,hasTouch:phone});
  page.on('pageerror',e=>errors.push(e.message));
  page.on('console',m=>{if(m.type()==='error'||/device lost|While validating|setup load failed/i.test(m.text()))errors.push(m.text().slice(0,150));});
  page.setDefaultTimeout(12000);
  if(hide)await page.addInitScript(()=>localStorage.setItem('jp.intro.hide','1'));
  await page.goto(new URL('?quality=low&'+query,base).href);
  await page.waitForFunction(()=>globalThis.jpDebug?.view()?.entities_supported());
  return page;
}
try{
  if(!only||only==='flags'){
    for(const off of ['', 'player','lighting','enemies','machinery','gelatin','intro','presets','player,-machinery,-lighting,-enemies,-gelatin,-intro,-presets']){
      const page=await open('flags=-'+off+'&setup=@workshop',false, !off.includes('intro'));
      const on=key=>!off.includes(key);
      const has=(sel)=>page.locator(sel).count().then(n=>n>0);
      for(const [key,selector] of Object.entries({player:'#work-player',lighting:'#work-light'})){
        assert.equal(await page.locator(selector).evaluate(el=>!el.hidden),on(key),key);
      }
      for(const [key,kind] of Object.entries({player:'player',machinery:'hammer',enemies:'walker',gelatin:'gelatin'})){
        assert.equal(await has('#blob-options option[value="'+kind+'"]'),on(key),kind);
      }
      const [player,robots,cube]=await page.evaluate(()=>{
        const v=jpDebug.view();
        return [v.runner_state(),v.robot_state(),v.gelatin_state().slice(2)].map(a=>!!a.length);
      });
      const workshop=on('player')&&on('machinery')&&on('presets');
      assert.deepEqual([player,robots,cube],[workshop,workshop&&on('enemies'),workshop&&on('gelatin')],off);
      if(!on('intro'))assert.equal(await has('#intro-card, #mob-tour, #intro-btn'),false);
      if(!on('presets'))assert.equal(await has('[data-preset]'),false);
      await page.close();
      console.log('pass',off||'defaults');
    }
  }
}finally{await browser.close();}
assert.deepEqual(errors,[]);
