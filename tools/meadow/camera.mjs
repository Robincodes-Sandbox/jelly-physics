export async function browser(page,base,out){
  const runs=[];
  for(const [width,height] of [[1280,720],[390,844]]){
    await page.setViewportSize({width,height});
    await page.goto(base+'?record&classic');
    await page.waitForFunction(()=>window.measure?.read().tick>12);
    await page.evaluate(()=>{
      window.path=[];
      const stage=document.getElementById('stage');
      const sample=()=>{
        const {tick,player,left,bottom,span,rise,zoom}=measure.read();
        const box=stage.getBoundingClientRect();
        const point=measure.aim([box.left+.33*box.width,box.top+.63*box.height]);
        const error=Math.hypot(point[0]-left-.33*span,point[1]-bottom-.37*rise);
        path.push([tick,player[0],player[1],left,bottom,span,rise,zoom,error].map(x=>+x.toFixed(4)));
        requestAnimationFrame(sample);
      };
      requestAnimationFrame(sample);
    });
    await page.keyboard.down('d');
    await page.waitForFunction(()=>measure.read().player[0]>280);
    await page.keyboard.down('Space');
    await page.waitForTimeout(415);
    await page.keyboard.up('Space');
    await page.screenshot({path:out+'/wide-'+width+'.png'});
    await page.keyboard.up('d');
    await page.keyboard.down('a');
    await page.waitForTimeout(860);
    await page.keyboard.up('a');
    await page.waitForTimeout(2000);
    runs.push({width,rows:await page.evaluate(()=>path)});
  }
  return runs;
}
export function check(runs,assert){
  for(const {rows,width} of runs){
    const min=Math.min(...rows.map(r=>r[7])),max=Math.max(...rows.map(r=>r[8]));
    const jump=Math.max(...rows.slice(1).map((r,i)=>Math.abs(r[7]-rows[i][7])));
    const rest=rows.slice(-15).map(r=>r[3]);
    console.log({width,min,max,jump,end:rows.at(-1)[7],drift:Math.max(...rest)-Math.min(...rest)});
    assert(min<.85&&rows.at(-1)[7]===1&&max<.6&&jump<.05);
    assert(Math.max(...rest)-Math.min(...rest)<.25);
    assert(rows.every(([,x,y,l,b,w,h])=>x-l>=10&&l+w-x>=10&&y-b>=0&&b+h-y>=34));
  }
}
