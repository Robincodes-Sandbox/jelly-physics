export async function browser(p,base){
  await p.goto(base+'?record');
  await p.waitForFunction(()=>window.measure?.read().tick>10);
  const start=await p.evaluate(()=>measure.read().tick);
  const state=()=>p.locator('#tuning input').evaluateAll(fields=>Object.fromEntries(fields.map(f=>[f.name,f.valueAsNumber])));
  const initial=await state();
  await p.click('#settings');
  for(const input of await p.locator('#tuning input').all())await input.press('End');
  const edited=await state();
  const end=await p.evaluate(()=>measure.read().tick);
  await p.reload();
  await p.waitForFunction(()=>window.measure?.read().tick>10);
  const retained=await state();
  await p.click('#settings');
  await p.click('#tuning button[type=reset]');
  const reset=await state();
  await p.click('#close');
  await p.keyboard.press('5');
  await p.waitForFunction(()=>measure.read().player[11]===5,null,{timeout:1500});
  const r=await p.locator('#stage').boundingBox();
  await p.mouse.move(r.x+r.width*.8,r.y+r.height*.5);
  const from=await p.evaluate(()=>measure.read().tick);
  await p.mouse.down();
  await p.waitForTimeout(1000);
  await p.mouse.up();
  return {initial,edited,retained,reset,start,end,ticks:await p.evaluate(()=>measure.read().tick)-from,state:await p.evaluate(()=>measure.read().player),water:await p.evaluate(()=>measure.read().particles)};
}
export function check(r,assert){
  console.log(r);
  assert.deepEqual(r.initial,r.reset);
  assert.deepEqual(r.edited,r.retained);
  assert(r.edited.speed>r.initial.speed&&r.end>r.start&&r.water>0&&r.water<=Math.ceil((r.ticks+2)*r.initial.speed/2.25));
}
