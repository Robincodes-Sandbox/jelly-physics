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
  const ceiling=await p.evaluate(async()=>{
    const {grotto}=await import('./grotto.js');
    const canvas=Object.assign(document.createElement('canvas'),{width:256,height:144});
    const c=canvas.getContext('2d');
    return [1,.9,.78].map(zoom=>{
      const rise=144/zoom;
      function opacity(bottom){
        c.clearRect(0,0,256,144);
        grotto(c,256,400,bottom,rise,true);
        return c.getImageData(112,8,1,1).data[3];
      }
      return [zoom,opacity(0),opacity(432-rise)];
    });
  });
  return {rows,ceiling};
}
export function check({rows,ceiling},assert){
  assert(rows.length===9&&new Set(rows.map(r=>r[3])).size===1);
  console.log('Cave and summit alpha by zoom',ceiling);
  assert(ceiling.every(([,cave,peak])=>cave>200&&peak===0));
}
