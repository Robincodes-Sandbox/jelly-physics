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
  page.on('request',r=>{if(r.url().includes('setups.php'))errors.push('Unexpected PHP request');});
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
    for(const off of ['', 'player','lighting','enemies','machinery','gelatin','pressure','intro','presets','player,-machinery,-lighting,-enemies,-gelatin,-intro,-presets']){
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
      assert.equal(await page.locator('#blob-options [data-blob-pressure]').evaluate(el=>el.parentElement.hidden),!on('pressure'));
      if(!on('intro'))assert.equal(await has('#intro-card, #mob-tour, #intro-btn'),false);
      if(!on('presets'))assert.equal(await has('[data-preset]'),false);
      await page.close();
      console.log('pass',off||'defaults');
    }
  }
  if(!only||only==='pressure'){
    const page=await open('start=empty');
    await page.click('#m-blob');
    const pressure=page.locator('#blob-options [data-blob-pressure]');
    await pressure.waitFor();
    assert.deepEqual(await pressure.evaluate(e=>[e.min,e.value,e.max]),['18.25','250','250']);
    const traces=[];
    for(const key of ['Home','End']){
      await pressure.press(key);
      const percent=Number(await pressure.inputValue());
      assert.equal(await pressure.evaluate(e=>e.nextElementSibling.value),percent+'%');
      const probe=await browser.newPage();
      const url=new URL('?pressure',base).href;
      await probe.route(url,r=>r.fulfill({contentType:'text/html',body:'<canvas width="176" height="136"></canvas>'}));
      await probe.goto(url);
      const result=await probe.evaluate(async({base,percent})=>{
        const gpu=await import(new URL('viewer/gpu/jp_webgpu.js',base));await gpu.default();
        let q;
        const submit=GPUQueue.prototype.submit;
        GPUQueue.prototype.submit=function(...args){q=this;return submit.apply(this,args);};
        const v=await gpu.GpuView.create_sandbox(document.querySelector('canvas'),168,132,.0375,.0375,12000);
        v.game_world(176,136);
        const rock=JSON.parse(v.materials()).find(m=>m.name==='rock').id;
        v.paint(rock,4,4,172,19);
        const id=v.spawn_blob_shape(88,110,1,0,0,percent/100);
        if(id==null)throw Error('blob placement');
        const samples=[];
        for(let t=0;t<240;t++){
          v.sense();v.step(0,0,false,false,0,0,0,0);await q.onSubmittedWorkDone();
          const a=v.entity_pose_v1(id);
          const speed=Math.hypot(a[2],a[3]);
          if(a.length!==8 || !a.every(Number.isFinite) || speed>8 || v.failed() || v.substeps()>=v.substep_cap() || a[1]-a[4]<18 || a[0]<4 || a[0]>172)throw Error('unsafe tick '+t+' '+a);
          samples.push([t,...[a[0],a[1]-a[4],speed,a[3],a[6]].map(n=>+n.toFixed(4))]);
        }
        return {percent,restitution:+v.entity_profile_v1(id)[1].toFixed(4),samples};
      },{base,percent});
      await probe.close();
      const min=Math.min(...result.samples.map(a=>a[2]));
      assert.ok(min<21);
      console.log(percent,result.restitution,min,...[3,4,5].map(i=>Math.max(...result.samples.map(a=>a[i]))));
      traces.push(result);
    }
    const peak=(trace,i)=>Math.max(...trace.samples.map(a=>a[i]));
    assert.ok(peak(traces[0],5)>peak(traces[1],5) && peak(traces[0],4)<peak(traces[1],4));
    await mkdir(dir,{recursive:true});
    await writeFile(dir+'/pressure.json',JSON.stringify({hz:60,fields:['tick','xPx','bottomPx','speedMps','vyMps','squash'],traces})+'\n');
    await page.close();
  }
  if(!only||only==='presets')for(const phone of [false,true]){
    const page=await open('start=empty',phone);
    const btn=page.locator('#setups-btn');
    await btn.click();
    const ids=await page.locator('#setups-list [data-preset]').evaluateAll(rows=>rows.map(row=>row.dataset.id));
    assert.equal(ids.length,10);
    for(const id of ids){
      const row=page.locator('#setups-list [data-id="'+id+'"]');
      const name=await row.locator('.nm').textContent();
      console.log('load',id,name);
      await row.locator('button').click();
      await page.waitForFunction(n=>document.querySelector('#setups-btn .now').textContent===n,name).catch(async e=>{
        console.log(errors,await page.locator('#notice').textContent(),await btn.textContent());throw e;
      });
      await page.waitForFunction(()=>jpDebug.view()?.ticks()>10);
      const inspect=()=>page.evaluate(()=>{
        const v=jpDebug.view();
        if(v.failed()||v.substeps()>=v.substep_cap())throw Error('solver failure');
        return {player:!!v.runner_state().length,particles:v.particles(),joints:[...v.mounts()],cube:v.gelatin_state().length>2};
      });
      const a=await inspect();
      console.log(phone?'phone':'desktop',id,a.particles,a.joints.length/14,a.joints[5]);
      assert.equal(a.player,id==='@workshop');
      if(id==='@chamber')assert.ok(a.cube);
      if(id==='@mill'||id==='@rotors'){
        assert.equal(a.joints.length,14*(phone&&id==='@mill'?1:2));
        const t=await page.evaluate(()=>jpDebug.view().ticks());
        await page.waitForFunction(t=>jpDebug.view().ticks()>t+12,t);
        const b=await inspect();
        for(let i=4;i<a.joints.length;i+=14)assert.ok(Math.abs(a.joints[i]-b.joints[i])>.02,id+' rotation');
      }
      if(!['@platforms','@levels'].includes(id))assert.ok(a.particles>0);
      if(id==='@platforms'||id==='@levels')assert.equal(a.particles,0);
      if(!phone && process.env.THUMBS){
        await page.mouse.move(2,2);
        await page.waitForFunction(()=>jpDebug.view().ticks()>=22);
        await page.locator('#panes').screenshot({path:'target/scene-'+id.slice(1)+'.png'});
      }
      await page.screenshot({path:'target/live-'+(phone?'phone':'desktop')+id+'.png'});
      if(!a.player)assert.ok(await page.evaluate(phone=>{
        const r=document.querySelector('.pane canvas:not(.over)').getBoundingClientRect();
        return r.left>=(phone?-1:document.querySelector('#tools').getBoundingClientRect().right) && r.right<=innerWidth+1 && r.top>=(phone?89:50) && r.bottom<=innerHeight+1;
      },phone),id+' framing');
      if(a.player)await page.click('#play-toggle');
      await btn.click();
    }
    await page.close();
  }
  if(!only||only==='intro')for(const phone of [false,true]){
    const page=await open('start=empty',phone,false);
    const modal=page.locator('#intro-card');
    await modal.waitFor();
    await page.waitForFunction(()=>[...document.querySelectorAll('#intro-card img')].every(img=>img.naturalWidth>0));
    const ids=await modal.locator('[data-scene]').evaluateAll(rows=>rows.map(row=>row.dataset.scene));
    assert.equal(ids.length,10);
    const rect=await modal.locator('.jp-modal').boundingBox();
    assert.ok(await modal.locator('.scene-row').evaluateAll(rows=>rows.every(r=>{
      const description=r.querySelector('div');
      return description.offsetHeight < 43 && r.scrollWidth<=r.clientWidth;
    })), 'single-line hints');
    assert.ok(rect.y>=0 && rect.y+rect.height<=page.viewportSize().height);
    await mkdir(dir,{recursive:true});
    await page.screenshot({path:dir+'/'+(phone?'phone':'desktop')+'.png'});
    await page.keyboard.press('Tab');
    assert.equal(await page.locator('#intro-card .jp-m-x:focus').count(),1);
    await page.keyboard.press('Shift+Tab');
    assert.equal(await page.locator('#intro-card .jp-m-ok:focus').count(),1);
    await page.keyboard.press('Escape');
    await modal.waitFor({state:'detached'});
    assert.equal(await page.locator('#intro-btn:focus').count(),1);
    const guide=page.locator('#intro-btn');
    const r=await guide.boundingBox();
    assert.ok(r.x>=0 && r.x+r.width<=page.viewportSize().width);
    await guide.click();
    await page.check('#intro-dont-show');
    await page.reload();
    await guide.waitFor();
    assert.equal(await modal.count(),0);
    for(const id of ids){
      await guide.click();
      const button=modal.locator('[data-scene="'+id+'"]');
      const name=await button.locator('..').locator('strong').textContent();
      if(phone)await button.tap();else await button.press('Enter');
      await modal.waitFor({state:'detached'});
      await page.waitForFunction(name=>document.querySelector('#setups-btn .now').textContent===name&&jpDebug.view()?.ticks()>4,name);
      console.log(phone?'tap':'enter',name);
      if(id==='@workshop')await page.click('#play-toggle');
    }
    await page.close();
  }
}finally{await browser.close();}
assert.deepEqual(errors,[]);
