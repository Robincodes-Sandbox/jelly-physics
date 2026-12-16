// ADR 0157. Run the actual classifier on a fixed grid, then switch it on
// and off over the same paused WebGPU frame in the real viewer.
import { chromium } from 'playwright';
import assert from 'node:assert/strict';
import { readFile, mkdir } from 'node:fs/promises';

const [url = 'http://127.0.0.1:8796/', out = 'target/inspection'] = process.argv.slice(2);
const draw = await readFile('crates/gpu/src/shaders/draw.wgsl', 'utf8');
const classifier = draw.slice(draw.indexOf('fn picture_kind('), draw.indexOf('// Fog for the flats'));
const browser = await chromium.launch({channel:'chromium',args:['--enable-unsafe-webgpu','--enable-gpu','--ignore-gpu-blocklist','--use-angle=metal']});
try {
  await mkdir(out, {recursive:true});
  const page = await browser.newPage({viewport:{width:1280,height:800}});
  const errors = [];
  page.on('pageerror', e=>errors.push(e.message));
  page.on('console', m=>{ if (/While validating|device lost|WGSL.*error/i.test(m.text())) errors.push(m.text().slice(0,400)); });
  await page.addInitScript(()=>localStorage.setItem('jp.intro.hide','1'));
  page.setDefaultTimeout(15000);
  await page.goto(new URL('?setup=@workshop&glitches=all',url).href);
  try {
    await page.waitForFunction(()=>globalThis.jpDebug?.view()?.ticks()>10);
    const panel = page.locator('#picture-inspector');
    await panel.waitFor();
    await page.keyboard.press('k');
    await page.waitForSelector('#pause[aria-pressed=true]',{state:'attached'});
    await panel.getByText('Paused · K resume').waitFor();
    assert.equal(await page.locator('#pause-sign').isVisible(),false);
    const tick = await page.evaluate(()=>{
      const v=jpDebug.view(), {width:w,height:h}=document.querySelector('canvas.workshop');
      const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
      v.set_hold_matter(true);
      const rect=(m,x,y,u,t)=>v.paint(ids[m],Math.round(x*w),Math.round(y*h),Math.round(u*w),Math.round(t*h));
      rect('water',.28,.12,.69,.41);
      const x=Math.floor(w*.2), y=Math.floor(h*.68);
      v.paint(ids.sand,x,y,x+1,y+1);
      v.paint(ids.sand,x+9,y,x+32,y+1);
      v.step(0,0,false,false,0,0,0,0);
      v.present();
      return v.ticks();
    });
    async function shot(name) {
      const bytes=await page.screenshot({path:out+'/'+name+'.png'});
      return page.evaluate(async data=>{
        const bmp=await createImageBitmap(new Blob([data],{type:'image/png'}));
        const ctx=new OffscreenCanvas(bmp.width,bmp.height).getContext('2d');
        ctx.drawImage(bmp,0,0);
        // Ignore the panel and toolbar. Read actual presented RGB after HDR.
        const p=ctx.getImageData(40,65,880,711).data;
        let count=0;
        for(let i=0;i<p.length;i+=4)if(p[i]>245&&p[i+1]<12&&Math.abs(p[i+2]-145)<18)count++;
        return count;
      },new Uint8Array(bytes));
    }
    const pick = panel.getByRole('combobox');
    assert.equal(await pick.inputValue(),'all');
    await pick.selectOption('depth');
    await page.waitForTimeout(180);
    const depth=await shot('depth');
    await panel.getByRole('button',{name:'Hide pink'}).click();
    await page.waitForTimeout(180);
    const plain=await shot('plain');
    await panel.getByRole('button',{name:'Show pink'}).click();
    for(const k of ['seams','strands','holes','specks','gaps','all']) await pick.selectOption(k);
    await page.waitForTimeout(180);
    const all=await shot('all');
    console.log({depth,plain,all});
    assert.ok(depth>100 && plain===0 && all>10);
    await page.keyboard.press('Shift+g');
    assert.equal(await panel.isVisible(),false);
    assert.equal(await page.locator('#pause-sign').isVisible(),true);
    assert.equal(await page.evaluate(()=>jpDebug.view().ticks()),tick);
    await page.keyboard.press('Shift+g');
    assert.equal(await panel.isVisible(),true);
    const result = await page.evaluate(async code=>{
      const gpu = await (await navigator.gpu.requestAdapter()).requestDevice();
      gpu.pushErrorScope('validation');
      const module = gpu.createShaderModule({code:`
        struct Controls { vw:u32, nmat:u32, nramp:u32, clear:u32, fh:f32, offx:f32, offy:f32, scale:f32, inspection:vec4<u32> }
        var<private> ctl: Controls;
        var<private> look: array<u32,82>;
        var<private> img: array<u32,81>;
        var<private> field: array<u32,81>;
        fn edge_at() -> u32 { return 0u; }
        @group(0) @binding(0) var<storage,read_write> found: array<u32>;
        ${code}
        @compute @workgroup_size(1)
        fn check(@builtin(global_invocation_id) id: vec3<u32>) {
          ctl.vw=9u; ctl.fh=9.0; ctl.scale=1.0; ctl.clear=1u;
          let k = id.x;
          let solid = 0xff506070u;
          if (k == 0u || k == 1u || k == 2u) { img[39]=solid; img[41]=solid; }
          if (k == 0u) { img[31]=solid; img[49]=solid; }
          if (k == 1u) { img[30]=solid; img[32]=solid; }
          if (k == 2u || k == 3u || k == 6u) { img[40]=solid; }
          if (k == 4u) { field[39]=0x80000u; field[41]=field[39]; field[31]=field[39]; field[49]=field[39]; }
          if (k == 5u) { field[40]=0x80000u; }
          if (k == 6u) { look[41]=1u; }
          if (k == 7u) { img[40]=0x50010101u; }
          if (k == 8u) {
            for (var i=1u;i<=7u;i++) {
              look[10u+i]=1u; look[64u+i]=1u; look[9u*i+2u]=1u; look[9u*i+8u]=1u;
            }
          }
          for (var bit=1u;bit<=32u;bit*=2u) {
            ctl.inspection.x=bit;
            if (inspect_picture(vec2<f32>(4.5,4.5))) { found[k] |= bit; }
          }
        }`});
      const pipe=await gpu.createComputePipelineAsync({layout:'auto',compute:{module,entryPoint:'check'}});
      const buf=gpu.createBuffer({size:36,usage:GPUBufferUsage.STORAGE|GPUBufferUsage.COPY_SRC});
      const dst=gpu.createBuffer({size:36,usage:GPUBufferUsage.MAP_READ|GPUBufferUsage.COPY_DST});
      const enc=gpu.createCommandEncoder(),pass=enc.beginComputePass();
      pass.setPipeline(pipe);
      pass.setBindGroup(0,gpu.createBindGroup({layout:pipe.getBindGroupLayout(0),entries:[{binding:0,resource:{buffer:buf}}]}));
      pass.dispatchWorkgroups(9);pass.end();
      enc.copyBufferToBuffer(buf,0,dst,0,36);
      gpu.queue.submit([enc.finish()]);
      const err=await gpu.popErrorScope();
      if(err)throw Error(err.message);
      await dst.mapAsync(GPUMapMode.READ);
      const masks=Array.from(new Uint32Array(dst.getMappedRange()));
      dst.unmap();gpu.destroy();
      return masks;
    },classifier);
    assert.deepEqual(result,[1,2,4,8,16,32,0,0,0]);
    console.log('GPU masks',result,'paused tick',tick);
    assert.deepEqual(errors,[]);
  } finally {
    if(errors.length)console.error(errors.slice(0,3));
  }
} finally { await browser.close(); }
