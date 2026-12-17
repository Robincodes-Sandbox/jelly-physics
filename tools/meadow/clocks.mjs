// Exercise both clients' actual accumulators, including zero and multi-step paints.
export async function browser(p,base){
  await p.addInitScript(()=>{
    const raf=requestAnimationFrame.bind(window);
    window.requestAnimationFrame=f=>{
      if(!['run','frame'].includes(f.name))return raf(f);
      window.nextPaint=f;
      return 1;
    };
  });
  const rows=[];
  for(const game of [false,true])for(const hz of [30,60,144]){
    await p.goto(game?base+'?record&quality='+(hz===60?'high':'low'):new URL('../?full&threads=1',base).href);
    await p.waitForFunction(game=>!!(window.nextPaint&&(game?window.measure:window.jpDebug?.view())),game,{timeout:8000});
    rows.push(await p.evaluate(async({game,hz})=>{
      const wait=()=>new Promise(r=>setTimeout(r,1));
      const frame=async time=>{
        const f=window.nextPaint;
        window.nextPaint=null;
        await f(time);
        for(let i=0;!window.nextPaint&&i<500;i++)await wait();
        if(!window.nextPaint)throw Error('lost frame');
      };
      const start=performance.now()+500;
      await frame(start);
      const v=game?null:jpDebug.view(),first=game?measure.read().tick:v.ticks();
      if(game){
        for(const code of ['KeyD','Space'])document.body.dispatchEvent(new KeyboardEvent('keydown',{code,bubbles:true}));
      }else{
        const water=JSON.parse(v.materials()).find(m=>m.name==='water').id;
        v.paint(water,20,14,45,48);
      }
      for(let i=1;i<=hz;i++)await frame(start+i*1000/hz+.01);
      if(game){
        const s=measure.read();
        return [game,hz,s.tick-first,s.player,s.left,s.zoom];
      }
      if(!v.request_print())throw Error('GPU copy busy');
      let hash='';
      for(let i=0;!hash&&i<200;i++){await wait();hash=v.take_print()}
      if(!hash)throw Error('GPU copy missing');
      return [game,hz,v.ticks()-first,hash];
    },{game,hz}));
  }
  return rows;
}
export function check(rows,assert){
  for(const r of rows){
    console.log(r.slice(0,3),r[0]?r[3].slice(0,4):r[3]);
    assert.equal(r[2],60);
    assert.deepEqual(r.slice(2),rows.find(b=>b[0]===r[0]).slice(2));
  }
  assert(rows[3][3][0]>135);
}
