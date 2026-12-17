export async function record(){
  const {GpuView,default:init}=await import('./gpu/jp_webgpu.js');
  await init();
  const v=await GpuView.create_sandbox(Object.assign(document.createElement('canvas'),{width:256,height:144}),248,140,.0375,.0375,16000);
  v.game_world(256,144);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  const soil=ids['packed soil'],loose=ids['loose soil'];
  v.paint(soil,32,4,160,24);
  const attempts=[];
  function release(x,expected=soil,id=loose){
    attempts.push([x,v.control_release(x,23,expected,id,0,1),v.material_at(x,23)===soil]);
  }
  release(56);
  v.control_regions(256,144,1);
  release(56,ids.rock);
  release(56,soil,0);
  release(56);
  release(56);
  release(57);
  return {attempts,read:Array.from(v.control_read())};
}
export function check({attempts,read},assert){
  console.log(attempts,read);
  assert.deepEqual(attempts.map(r=>r.slice(1)),[[false,true],[false,true],[false,true],[true,false],[false,false],[false,true]]);
  assert.equal(read[3],1);
}
