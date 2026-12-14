// Check both ways in, including a direct link with no custom setup service.
import { createRequire } from 'node:module';
import assert from 'node:assert/strict';
const { chromium } = createRequire('/Users/robin/Projects/node_modules/')('playwright');
const browser = await chromium.launch({
  channel: 'chromium',
  args: ['--enable-unsafe-webgpu', '--enable-gpu', '--ignore-gpu-blocklist', '--use-angle=metal'],
});
const [base, output] = process.argv.slice(2);
try {
  for (const [name, width, height] of [['desktop', 1280, 800], ['wide', 1640, 700], ['phone', 390, 740]]) {
    const mobile = name === 'phone';
    const page = await browser.newPage({
      viewport: { width, height }, isMobile: mobile, hasTouch: mobile, ignoreHTTPSErrors: true,
    });
    const errors = [];
    page.setDefaultTimeout(6500);
    page.on('pageerror', error => errors.push(error.message));
    page.on('console', m => {
      if (/rust panic|While (validating|calling) \[|\[Invalid |device lost|setup load failed/i.test(m.text())) errors.push(m.text().slice(0, 180));
    });
    await page.route('**/notes/setups.php', route => route.fulfill({ contentType: 'text/plain', body: 'local fixture' }));
    const quality = name === 'wide' ? 'high' : 'low';
    const open = async param => {
      await page.goto(new URL('?quality=' + quality + '&' + param, base).href);
      await page.waitForFunction(() => globalThis.jpDebug?.view()?.entities_supported());
      const skip = page.getByRole('button', { name: /skip tour|play now/i });
      if (await skip.isVisible()) await skip.click();
    };
    try {
      const light = page.locator('#work-light'), player = page.locator('#work-player');
      if (name === 'desktop') {
        await open('start=empty');
        await player.click();
        assert.equal(await page.locator('#blob-options [data-entity-kind]').inputValue(), 'player');
        await page.mouse.click(width * .52, height * .70);
        await page.waitForFunction(() => jpDebug.view().runner_state()[9]);
        // Use the real play surface so a competing paint gesture cannot
        // silently swallow the held control or spray the default material.
        await page.keyboard.press('5');
        await page.locator('#runner-material').selectOption({label:'sand'});
        await page.waitForFunction(()=>jpDebug.view().runner_state()[11]===5);
        await page.mouse.move(width*.68,height*.55);
        await page.mouse.down();
        await page.waitForFunction(()=>jpDebug.view().particles()>24);
        await page.mouse.up();
        await page.waitForFunction(()=>jpDebug.view().copy().length>120);
        const stream=await page.evaluate(()=>{
          const v=jpDebug.view(), p=v.copy();
          const id=JSON.parse(v.materials()).find(m=>m.name==='sand').id;
          let sand=0;
          for(let k=4;k<p.length;k+=5)if(p[k]===id)sand++;
          return sand;
        });
        assert.ok(stream>12,'play pointer must emit selected sand');
        await page.keyboard.press('Escape');
        const kind=page.locator('[data-entity-kind]');
        await kind.selectOption('walker');
        await page.mouse.click(width * .72,height * .62);
        await page.waitForFunction(()=>jpDebug.view().robot_state().length===8);
        await kind.selectOption('drone');
        await page.mouse.click(width * .35,height * .47);
        await page.waitForFunction(()=>jpDebug.view().robot_state().length===16);
        await page.locator('#setups-btn').click();
        await page.locator('[data-id="@workshop"] button').click();
      } else await open('setup=@workshop');
      await page.waitForFunction(() => document.querySelector('#setups-btn .now').textContent === 'Workshop'
        && jpDebug.view()?.runner_state()[9] && jpDebug.view().ticks() >= 35);
      assert.equal(await page.locator('#setups-btn .now').textContent(), 'Workshop');
      assert.ok(await page.locator('#runner-hud.playing').isVisible());
      assert.equal(await light.textContent(), 'Light on');
      const result = await page.evaluate(() => {
        const v = jpDebug.view(), a = v.runner_state();
        return { hp: a[5], grounded: a[9], particles: v.particles(), mounts: v.mounts().length/14,
          robots: v.robot_state().length/8, cube: v.gelatin_state().length, peak: Math.max(v.body_speed(), v.vmax()), failed: v.failed() };
      });
      console.log(name, result);
      assert.ok(result.hp >= 99 && result.grounded && result.particles > 0 && !result.failed && result.peak < 30);
      assert.ok(result.robots >= 2 && result.mounts >= 1 && (mobile || result.cube > 2));
      if (output) await page.screenshot({path: output + '-' + name + '.png'});
      const picker=page.locator('#runner-material');
      await page.locator('#slot-pick').click();
      await page.getByRole('button',{name:'5 Hose'}).click();
      await page.waitForFunction(()=>jpDebug.view().runner_state()[11]===5);
      assert.ok(await picker.isVisible());
      const pressure=page.getByRole('slider',{name:'Hose pressure'});
      assert.equal(await pressure.inputValue(),'6');
      await pressure.click({position:{x:65,y:6}});
      await page.waitForFunction(()=>jpDebug.view().runner_state()[22]===1000*Number(document.querySelector('#hose-strength').value)
        && jpDebug.view().runner_state()[22]>6000);
      assert.equal(await page.locator('#hose-reading').textContent(),await pressure.inputValue()+' kPa');
      assert.equal(await pressure.getAttribute('max'),'120');
      await pressure.press('End');
      await page.waitForFunction(()=>jpDebug.view().runner_state()[22]===120000);
      assert.equal(await page.locator('#hose-reading').textContent(),'120 kPa');
      await pressure.blur();
      const power=await page.locator('#hose-power').boundingBox();
      assert.ok(power.x>=0 && power.x+power.width<=width && power.y+power.height<=height);
      assert.equal(await picker.locator('option:checked').textContent(),'water');
      await picker.selectOption({label:'honey'});
      const bounds=await picker.boundingBox();
      assert.ok(bounds.x>=0 && bounds.x+bounds.width<=width && bounds.y+bounds.height<=height);
      if(output)await page.screenshot({path:output+'-'+name+'-hose.png',animations:'disabled'});
      if(mobile){await page.locator('#slot-pick').click();await page.getByRole('button',{name:'4 Auto'}).click();}
      else await page.keyboard.press('4');
      await page.waitForFunction(()=>jpDebug.view().runner_state()[11]===4);
      assert.ok(await picker.isHidden() && await pressure.isHidden());
      await page.locator('#play-toggle').click();
      await light.click();
      assert.equal(await light.textContent(), 'Light off');
      await light.click();
      assert.equal(await light.textContent(), 'Light on');
      await player.click();
      assert.ok(await page.locator('#runner-hud.playing').isVisible());
      assert.deepEqual(errors, []);
    } catch(e) {
      if (output) await page.screenshot({path: output + '-error.png'});
      console.log(errors);
      throw e;
    } finally { await page.close(); }
  }
} finally { await browser.close(); }
