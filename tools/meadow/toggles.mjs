export async function browser(p,base){
  await p.goto(base+'?record');
  await p.waitForFunction(()=>window.measure?.read().tick>3);
  const read=()=>p.evaluate(()=>[measure.read().tick,...Array.from(document.querySelectorAll('#feel input[type=range]'),i=>[i.name,i.valueAsNumber,i.disabled])]);
  await p.click('#assist');
  const initial=await read();
  for(const input of await p.locator('#feel input[type=range]').all())await input.press('End');
  for(const box of await p.locator('#feel input[type=checkbox]').all())await box.click();
  const edited=await read();
  await p.reload();
  await p.waitForFunction(()=>window.measure?.read().tick>3);
  const stored=await read();
  await p.click('#assist');
  await p.click('#feel button[type=reset]');
  const reset=await read();
  await p.click('#feel button[type=button]');
  await p.keyboard.press('1');
  await p.waitForFunction(()=>measure.read().player[11]===1);
  return {initial,edited,stored,reset};
}
export function check({initial,edited,stored,reset},assert){
  assert.equal(initial.length,14);
  assert(edited[0]>initial[0]&&edited.slice(1).every(a=>a[2]));
  assert(stored.slice(1).every(a=>a[2]));
  assert.deepEqual(initial.slice(1),reset.slice(1));
}
