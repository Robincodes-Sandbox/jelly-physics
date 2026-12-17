// Park the real game after a completed tick. Only change the presentation camera.
export async function browser(p,base,out){
  await p.setViewportSize({width:1024,height:722});
  await p.addInitScript(()=>{
    const raf=requestAnimationFrame.bind(window);
    window.requestAnimationFrame=f=>raf(t=>{
      if(f.name==='run'&&window.measure?.read().tick>=5){window.parked=true;return}
      f(t);
    });
  });
  await p.goto(base+'?record');
  await p.waitForFunction(()=>window.parked);
  await p.evaluate(()=>measure.overview?.());
  const rows=[];
  for(let i=0;i<9;i++){
    rows.push(await p.evaluate(async i=>{
      const {stream}=await import('./stream.js');
      const {highlands}=await import('./highlands.js');
      const x=i%3*256,y=Math.floor(i/3)*144;
      const layer=document.querySelector('#layer');
      const s=document.querySelector('#stage').clientWidth/256;
      Object.assign(layer.style,{width:768*s+'px',height:432*s+'px',transform:'translate('+(-x*s)+'px,'+((y-288)*s)+'px)'});
      stream(document.querySelector('#sky'),487,highlands(487).arches)(x,256,y,144);
      return [i,x,y,measure.read().tick];
    },i));
    await p.locator('#stage').screenshot({path:out+'/room-'+i+'.png'});
  }
  return rows;
}
export function check(rows,assert){assert(rows.length===9&&new Set(rows.map(r=>r[3])).size===1)}
