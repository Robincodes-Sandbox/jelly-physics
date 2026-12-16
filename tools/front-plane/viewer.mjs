import {writeFileSync} from 'node:fs';

export async function viewers(browser,base,out){
  const result=[];
  for(const quality of ['low','high'])for(const [mode,query] of Object.entries({
    simple:'?',tools:'?full',flats:'?flats=3',workshop:'?setup=@workshop',cpu:'?gpu=0',demo:'demo/?'
  })){
    const p=await browser.newPage({viewport:{width:1200,height:750}});
    const errors=[],record={mode,quality,errors};
    result.push(record);
    p.on('pageerror',e=>errors.push(e.message));
    p.on('console',m=>{if(/While validating|device lost|rust panic/.test(m.text()))errors.push(m.text().slice(0,250))});
    try{
      p.setDefaultTimeout(30000);
      await p.addInitScript(()=>localStorage.setItem('jp.intro.hide','1'));
      await p.goto(new URL(query+'&quality='+quality,base).href);
      const ready=async()=>{
        await p.waitForFunction(mode=>{
          if(mode==='demo')return window.demo?.stats?.ticks>0;
          if(!window.jpDebug)return false;
          if(mode==='cpu'){
            const {jp,h}=jpDebug.cpu();
            return !jpDebug.view()&&h!=null&&document.getElementById('status')?.textContent.includes('cpu wasm')&&
              /t [0-9.]+ s/.test(document.getElementById('label')?.textContent);
          }
          const v=jpDebug.view();
          return v?.ticks()>0&&(mode!=='workshop'||v.runner_state()[9]);
        },mode);
      };
      await ready();
      if(mode==='workshop'){
        const skip=p.getByRole('button',{name:/skip tour|play now/i});
        if(await skip.isVisible())await skip.click();
      }
      const read=()=>p.evaluate(mode=>{
        if(mode==='demo')return {tick:demo.stats.ticks};
        if(mode==='cpu')return {tick:Math.round(60*Number(document.getElementById('label').textContent.match(/t ([0-9.]+) s/)[1]))};
        const v=jpDebug.view(),b=document.querySelector('canvas.workshop')?.getBoundingClientRect();
        return {tick:v.ticks(),count:v.particles(),flats:v.flats(),x:b?.x,width:b?.width};
      },mode);
      const advance=async()=>{
        const a=await read();
        for(let i=0;i<100;i++){
          await p.evaluate(()=>new Promise(requestAnimationFrame));
          const b=await read();
          if(b.tick>a.tick+2)return [a,b];
        }
        throw Error('clock stopped');
      };
      record.range=await advance();
      if(mode==='flats'&&record.range[0].flats!==3)throw Error('wrong flat count');
      if(mode==='workshop'){
        const toggle=async()=>{
          if(!await p.locator('#follow-camera').isVisible())await p.locator('#play-help').click();
          await p.locator('#follow-camera').click();
        };
        await toggle();
        await p.mouse.move(900,350);
        await advance();
        const a=await read();
        await p.keyboard.down('KeyD');
        await p.waitForFunction(t=>jpDebug.view().ticks()>=t+35,a.tick);
        await p.keyboard.up('KeyD');
        const b=await read();
        await p.evaluate(()=>{if(!jpDebug.pad().paused)document.getElementById('pause')?.click()});
        if(!await p.evaluate(()=>jpDebug.pad().paused))await p.keyboard.press('Space');
        await p.waitForFunction(()=>jpDebug.pad().paused);
        const paused=await read();
        await toggle();
        const end=await read();
        record.camera={a,b,paused,end};
        if(a.x===b.x||paused.width===end.width||paused.count!==end.count||paused.tick!==end.tick)throw Error('camera or paused inventory');
      }
      if(mode==='simple'){
        await p.reload();
        await ready();record.reload=await advance();
      }
    }catch(e){errors.push(e.message.slice(0,250))}
    finally{await p.close()}
    console.log(mode,quality,errors);
    writeFileSync(out+'/routes.json',JSON.stringify(result,null,2)+'\n');
  }
  return result;
}
