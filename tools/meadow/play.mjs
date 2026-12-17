import {readFile} from 'node:fs/promises';

// Play the recorded route through real key handlers and the game loop. Pin
// frame timestamps to one physics tick, including on a 120 Hz display.
export async function browser(p,base,out){
  const {rows}=JSON.parse(await readFile(out+'/climb.json','utf8'));
  const end=rows.findIndex(r=>r[3]>=709&&r[4]>=316&&r[8]) + 3;
  if(end<10)throw Error('No summit in reference');
  const stops=[1,190,418,812,end];
  await p.addInitScript(({input,stops})=>{
    const raf=window.requestAnimationFrame.bind(window);
    let frame=0,last=-1;
    const held=new Set();
    window.captures=[];
    window.requestAnimationFrame=fn=>fn.name!=='run'?raf(fn):raf(function replay(){
      const state=window.measure?.read();
      const t=state?.tick??0;
      if(window.hold)return raf(replay);
      if(t!==last){
        last=t;
        if(stops.includes(t)){
          captures.push([t,...state.player.slice(0,6),state.left,state.bottom,state.zoom]);
          window.hold=true;
          last=-1;
          stops.shift();
          return raf(replay);
        }
        const [axis,press,sustain]=input[t]||[0,0,0];
        for(const [code,down] of [['KeyD',axis===1],['KeyA',axis===-1],['Space',!!(press||sustain)]]){
          if(down===held.has(code))continue;
          if(down)held.add(code);else held.delete(code);
          document.body.dispatchEvent(new KeyboardEvent(down?'keydown':'keyup',{code,bubbles:true}));
        }
      }
      fn(frame++*16.666668);
    });
  },{input:rows.slice(0,end).map(r=>r.slice(0,3)),stops});
  await p.goto(base+'?record');
  for(const [i,name] of ['meadow','ravine','ascent','ridge','summit'].entries()){
    await p.waitForFunction(n=>window.hold&&window.captures.length===n,i+1,{timeout:45000});
    await p.screenshot({path:out+'/'+name+'.png'});
    if(name!=='summit')await p.evaluate(()=>window.hold=false);
  }
  const {points,label}=await p.evaluate(()=>({points:captures,label:document.querySelector('#route').title}));
  const misses=points.map(([t,x,y])=>+Math.hypot(rows[t-1][3]-x,rows[t-1][4]-y).toFixed(3));
  return {points,label,misses};
}
export function check(r,assert){
  console.log(r);
  assert(r.misses.every(n=>n<.002));
  assert.equal(r.label,'Summit reached');
}
