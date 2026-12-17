// Test the rendered interior of the sun between adjacent logical scanlines,
// where canvas antialiasing once admitted the sky through a fractional gap.
export async function browser(p,base){
  const stripes=await p.evaluate(async()=>{
    const {stream}=await import('./stream.js'),series=[];
    const canvas=document.body.appendChild(document.createElement('canvas'));
    for(const h of [409,510,574,576,721]){
      canvas.style.width='1024px';canvas.style.height=h+'px';
      // Seed 13 keeps the sample column free of clouds at all five widths.
      const draw=stream(canvas,13);
      for(let i=0;i<16;i++){
        const l=i*.33;
        draw(l,1024*144/h,0,144);
        const k=h/144,x=Math.round(.68*1024-l*.07*k),y=Math.ceil(25*k);
        const a=canvas.getContext('2d').getImageData(x,y,1,Math.floor(10*k)).data;
        let dim=0;
        for(let j=0;j<a.length;j+=4)dim+=a[j]<248||a[j+1]<220;
        series.push([h,i,dim]);
      }
    }
    return series;
  });
  const settings=[];
  for(const os of [false,true]){
    await p.setViewportSize(os?{width:390,height:844}:{width:768,height:1024});
    await p.emulateMedia({reducedMotion:os?'reduce':'no-preference'});
    await p.goto(base+'?record');
    await p.waitForFunction(()=>window.measure?.read().tick>5);
    if(!os){
      await p.click('#assist');
      await p.check('input[name=reduced]');
      await p.click('#feel button[type=button]');
    }
    await p.keyboard.down('d');
    settings.push(await p.evaluate(async()=>{
      const a=[];
      for(let i=0;i<75;i++){
        await new Promise(requestAnimationFrame);
        const {zoom,tick,player,span}=measure.read();
        a.push([tick,zoom,player[0],document.querySelector('#stage').style.getPropertyValue('--shake'),span]);
      }
      localStorage.clear();
      return a;
    }));
    await p.keyboard.up('d');
  }
  return {stripes,settings};
}
export function check({stripes,settings},assert){
  const shaded=stripes.filter(r=>r[2]>0);
  console.log('Sun interior dimmed',shaded.length,'of',stripes.length);
  for(const run of settings){
    assert(run.at(-1)[2]-run[0][2]>15);
    assert(run.every(([,z,,shake,span])=>z===1&&shake==='0px 0px'&&Math.abs(span-288)<.01));
  }
  assert.equal(shaded.length,0);
}
