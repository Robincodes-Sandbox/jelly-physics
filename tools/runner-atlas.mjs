// Pack the source sheet as bottom-up game cells. One alpha decision feeds rendering and contacts.
import { chromium } from '/Users/robin/Projects/node_modules/playwright/index.mjs';
import { readFileSync, writeFileSync } from 'node:fs';
const browser = await chromium.launch({channel:'chromium', args:['--disable-gpu']});
try {
  const page = await browser.newPage();
  const frames = await page.evaluate(async src => {
    const im = new Image();
    im.src = src;
    await im.decode();
    const ctx = document.createElement('canvas').getContext('2d', {willReadFrequently:true});
    ctx.canvas.width = im.width;
    ctx.canvas.height = im.height;
    ctx.drawImage(im, 0, 0);
    const cells = [];
    for(let j=0;j<6;j++) {
      const w=im.width/3, h=im.height/2;
      const a=ctx.getImageData(j%3*w, Math.floor(j/3)*h, w,h).data;
      let x0=w,y0=h,x1=0,y1=0;
      for(let y=0;y<h;y++) for(let x=0;x<w;x++) if(a[(y*w+x)*4+3]>=150) {
        x0=Math.min(x0,x); x1=Math.max(x1,x);
        y0=Math.min(y0,y); y1=Math.max(y1,y);
      }
      const scale=(y1-y0+1)/[36,36,36,36,33,29][j];
      for(let y=0;y<36;y++) for(let x=0;x<26;x++) {
        const u=Math.floor((x0+x1+1)*.5 + (x-12.5)*scale);
        const v=Math.floor(y1+1-(y+.5)*scale);
        const k=(v*w+u)*4;
        if(u>=0 && u<w && v>=0 && v<h && a[k+3]>=128) cells.push(a[k],a[k+1],a[k+2],255);
        else cells.push(0,0,0,0);
      }
    }
    return cells;
  }, 'data:image/png;base64,' + readFileSync('data/runner/source.png').toString('base64'));
  writeFileSync('data/runner/cells.rgba',Buffer.from(frames));
} finally { await browser.close(); }
