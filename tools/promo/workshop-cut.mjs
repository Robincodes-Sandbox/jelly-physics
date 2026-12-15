// Nine straight cuts. Capture at 60 ticks/s, keep every tick for the half-speed shots.
import {createRequire} from 'node:module';
import {execFileSync} from 'node:child_process';
import {readFileSync, existsSync} from 'node:fs';
const {chromium}=createRequire('/Users/robin/Projects/node_modules/')('playwright');
const cut=[
  // take, first tick, frames, ticks/frame
  ['crest',15,90,1], ['leap',6,75,2], ['mill',4,90,1],
  ['pins',3,75,1], ['race',1,84,2], ['kiln',11,81,1],
  ['drops',8,75,1], ['swirl',10,90,2], ['bounce',2,90,2]
];
const dir='target/reel';
const browser=await chromium.launch({channel:'chromium'});
try{
  const page=await browser.newPage({viewport:{width:1920,height:1080}});
  const font='/Users/robin/Work/sol-sep-26/src/fonts/inter-tight.woff2';
  const face=existsSync(font)?'@font-face{font-family:Tight;src:url(data:font/woff2;base64,'+readFileSync(font).toString('base64')+')}':'';
  await page.setContent(`<style>${face}
    body{margin:0;background:linear-gradient(#071527aa,transparent 55%);text-align:center;
    font:700 138px/1 Tight,system-ui;color:#faf8ed;letter-spacing:-.045em;padding-top:132px}
    b{font-weight:700;color:#ffd158;margin-right:.04em}
    p{font-size:48px;letter-spacing:-.02em;font-weight:500;margin:26px 0 0}
    </style><b>Jelly</b> Physics<p>solarise.dev</p>`);
  await page.evaluate(()=>document.fonts.ready);
  await page.screenshot({path:dir+'/title.png',omitBackground:true});
}finally{await browser.close();}
execFileSync('python3',['tools/promo/workshop-score.py']);
const args=['-v','error','-y','-filter_complex_threads','3'];
const filters=[];
for(const [i,[take,first,count,step]] of cut.entries()){
  for(let tick=first;tick<first+count*step;tick++){
    if(!existsSync(dir+'/'+take+'/'+tick+'.png'))throw Error(take+' missing tick '+tick);
  }
  args.push('-framerate','30','-start_number',String(first),'-i',dir+'/'+take+'/%d.png');
  const select=step===1?'':"select='not(mod(n,2))',";
  filters.push(`[${i}:v]trim=end_frame=${count*step},${select}setpts=N/(30*TB),scale=1920:1080:flags=neighbor:out_color_matrix=bt709,setsar=1,format=yuv420p[s${i}]`);
}
const title=cut.length;
args.push('-loop','1','-framerate','30','-i',dir+'/title.png','-i',dir+'/mix.wav');
filters.push(`[${title}:v]trim=end_frame=90,format=rgba,fade=in:s=15:n=10:alpha=1[t]`,
  '[s8][t]overlay=shortest=1[last]',
  cut.slice(0,-1).map((_,i)=>'[s'+i+']').join('')+'[last]concat=n=9:v=1:a=0[film]');
args.push('-filter_complex',filters.join(';'),'-map','[film]','-map',(title+1)+':a',
  '-r','30','-c:v','libx264','-threads','5','-crf','15','-preset','fast','-pix_fmt','yuv420p',
  '-g','60','-colorspace','bt709','-color_primaries','bt709','-color_trc','bt709',
  '-af','volume=2.5dB,aresample=192000,alimiter=limit=0.67:attack=5:release=75:level=false:latency=true,aresample=48000','-c:a','aac','-b:a','192k','-movflags','+faststart',
  '-metadata','title=Jelly Physics','tools/promo/jelly-physics-x.mp4');
execFileSync('ffmpeg',args,{stdio:'inherit'});
