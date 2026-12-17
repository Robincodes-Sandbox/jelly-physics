export async function browser(p,base,out){
  const layouts=[],shots=[];
  for(const [width,height] of [[390,844],[844,390],[1280,720]]){
    await p.setViewportSize({width,height});
    await p.goto(base+'?record');
    await p.waitForFunction(()=>window.measure?.read().tick>=12);
    const layout=await p.evaluate(()=>{
      const stage=document.querySelector('#stage').getBoundingClientRect();
      const buttons=[...document.querySelectorAll('nav button,#settings,#restart')];
      const visible=buttons.filter(b=>{
        const r=b.getBoundingClientRect();
        return r.width>1&&r.left>=0&&r.right<=innerWidth+1&&r.bottom<=innerHeight+1&&(r.bottom<=stage.top||r.top>=stage.bottom);
      }).length;
      return {width:innerWidth,height:innerHeight,visible,hero:36*stage.height/measure.read().rise};
    });
    layouts.push(layout);
    if(width===390)await p.screenshot({path:out+'/handset.png'});
    if(width!==1280)continue;
    for(const slot of [7,8,6]){
      const rect=await p.locator('#stage').boundingBox();
      if(slot===7)await p.locator('nav button').nth(6).click();
      else await p.keyboard.press(String(slot));
      await p.mouse.move(rect.x+rect.width*.74,rect.y+rect.height*(slot===8?.76:.45));
      const t=await p.evaluate(()=>measure.read().tick);
      await p.mouse.down();
      await p.waitForFunction(n=>measure.read().tick>=n,t+(slot===7?12:44));
      await p.screenshot({path:out+'/slot-'+slot+'.png'});
      await p.mouse.up();
      await p.waitForTimeout(300);
      shots.push(await p.evaluate(()=>[document.querySelector('nav [aria-pressed=true]').textContent,measure.read().particles,measure.read().player[5]]));
    }
  }
  await p.goto(base+'?pool&record');
  await p.waitForFunction(()=>window.measure?.read().tick>=75);
  await p.screenshot({path:out+'/spring.png'});
  await p.click('#drop');
  await p.waitForFunction(()=>document.querySelector('#drop').disabled);
  await p.waitForTimeout(760);
  await p.screenshot({path:out+'/spill.png'});
  return {layouts,shots};
}
export function check({layouts,shots},assert){
  console.log(layouts,shots);
  assert(layouts.every(l=>l.visible===10&&l.hero>60));
  assert(shots.every(([name,n,hp],i)=>name.startsWith([7,8,6][i])&&hp>0&&n>(i?shots[i-1][1]:0)));
}
