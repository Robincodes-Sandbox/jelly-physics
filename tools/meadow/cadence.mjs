// Observe the real client without replacing its timestamps or scheduling.
export async function browser(page,base){
  await page.goto(base+'?record&seed=487&quality=high');
  await page.waitForFunction(()=>window.measure?.read().tick>=12);
  await page.evaluate(()=>{
    const out=window.trace=[];
    let prev=0;
    function paint(){
      const {tick,particles,player}=measure.read();
      if(prev!==tick){
        prev=tick;
        out.push([tick,+performance.now().toFixed(2),particles,player[5],+document.querySelector('#slow').hidden]);
      }
      requestAnimationFrame(paint);
    }
    requestAnimationFrame(paint);
  });
  const wait=t=>page.waitForFunction(t=>measure.read().tick>=t,t,{timeout:60000});
  const r=await page.locator('#stage').boundingBox();
  await page.mouse.move(r.x+r.width*.65,r.y+r.height*.55);
  await wait(150);
  await page.keyboard.press('8');
  await page.mouse.down();
  await wait(1050);
  await page.mouse.up();
  await wait(1150);
  return page.evaluate(()=>trace);
}
export function check(rows,assert){
  for(const [from,to] of [[30,145],[190,520],[920,1140]]){
    const r=rows.filter(a=>a[0]>=from&&a[0]<=to);
    const times=r.slice(1).map((a,i)=>a[1]-r[i][1]).sort((a,b)=>a-b);
    const tickRate=1000*(r.at(-1)[0]-r[0][0])/(r.at(-1)[1]-r[0][1]);
    console.log(from,to,'p95',times[Math.floor(times.length*.95)],'paint/s',1000*times.length/(r.at(-1)[1]-r[0][1]),'ticks/s',tickRate,'stock',r.at(-1)[2]);
    assert(r.length>20&&r.every(a=>a[3]>0&&a[2]<=18000)&&tickRate<=63);
  }
  assert(Math.max(...rows.map(a=>a[2]))>=4000);
}
