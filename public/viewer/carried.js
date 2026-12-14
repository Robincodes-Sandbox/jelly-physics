// Pixel attachments for the six existing poses. The game supplies the shoulder and the clear tip.
const ink='#12131f', iron='#3c465e', steel='#829bb2', white='#d2eef6';
const metal=[ink,iron,steel,white,'#8d412c','#d78a44','#ffc568','#233044'];
const tools=[
  null,
  [
    '..............0..0',
    '......000000000000',
    '.....0333332222220',
    '.....0221aa1111100',
    '.....0111110000000',
    '......0540100.....',
    '......040000......',
    '.....0440.........',
    '.....0000.........',
  ],
  [
    '.......................0.',
    '.......000000000000000000',
    '......0322233333222222230',
    '000000021aa11111111111110',
    '0655540111110045555500000',
    '054440000010005454540....',
    '04400..04000.00000000....',
    '000....040...............',
    '.......00................',
  ],
  [
    '.........00000..........',
    '........022010...0000000',
    '.....0000000000000233320',
    '000002333323333220122220',
    '0222012221aa221110111110',
    '011101171177111710177770',
    '000001111111111110111110',
    '....00004000000000000000',
    '.......04010..0100......',
    '......044000..000.......',
    '......000...............',
  ],
  [
    '...........00000.........',
    '..........03aaa20........',
    '.....00000000000000000000',
    '0000032221a1a1a1333322220',
    '02110111110a0a01111111110',
    '0110000440000000a0a000000',
    '000...040.02210.000......',
    '......00..01110..........',
    '..........00000..........',
  ],
  [
    '.........00000..........',
    '........03aaa20....0000.',
    '......000222220000062200',
    '.....0321111112222165330',
    '.....01aaaaaaa1111165220',
    '.....0011111110000062200',
    '....0a004000010....0000.',
    '...0a0.00...00..........',
    '...0a0..................',
  ]
].map((rows,i)=>{
  if(!rows)return null;
  const c=document.createElement('canvas');
  c.width=rows[0].length;c.height=rows.length;
  const g=c.getContext('2d');
  rows.forEach((row,y)=>[...row].forEach((v,x)=>{
    if(v==='.')return;
    g.fillStyle=v==='a'?['','#5edcf6','#ffac38','#cb94ff','#ff6864','#34e1db'][i]:metal[+v];
    g.fillRect(x,y,1,1);
  }));
  return c;
});

// The two sleeves meet separate glove positions. Work in the mirrored shoulder frame so there is
// no upside-down artwork when tracking the pointer behind the player.
export function drawHeld(g,a,d,origin) {
  const slot=a[11], face=a[4]>=6?-1:1;
  const [sx,sy,tx,ty,angle,kick]=a.subarray(14);
  const tool=tools[slot];
  if(!tool)return;
  const reach=Math.hypot(tx-sx,ty-sy)/d;
  const t=1-kick/.18;
  const snap=kick>0 ? Math.sin(Math.min(1,t*6)*Math.PI/2)*Math.pow(1-t,2) : 0;
  const tilt=Math.atan2(-Math.sin(angle),Math.abs(Math.cos(angle)))-snap*[0,.14,.19,.11,.08,0][slot];
  // Gather the flexible hose at the shoulder. Keep both hands on the visible
  // length, with the nozzle at the swept tip even when up against a wall.
  const length=slot===5?Math.min(tool.width,Math.round(reach)):tool.width;
  const shift=slot===5?0:Math.max(-tool.width+4,reach-tool.width)-snap*(slot===1?2:3);
  const wrist=(x,y)=>[(shift+x)*Math.cos(tilt)-y*Math.sin(tilt),(shift+x)*Math.sin(tilt)+y*Math.cos(tilt)];
  const rear=wrist(slot===5?Math.min(7,length*.32):7,3);
  const front=wrist(slot===5?Math.min(16,length*.7):slot===1?9:16,3);
  g.save();
  g.translate(Math.round(sx-origin[0]),Math.round(origin[1]-sy));
  g.scale(d*face,d);
  function arm(x,y,knee,hand,colour,highlight) {
    const ex=(x+hand[0])*.5-1,ey=(y+hand[1])*.5+knee;
    const path=(w,c,dy)=>{
      g.strokeStyle=c;g.lineWidth=w;g.lineJoin='round';g.lineCap='round';
      g.beginPath();g.moveTo(x,y+dy);g.lineTo(ex,ey+dy);g.lineTo(hand[0],hand[1]+dy);g.stroke();
    };
    path(5,ink,0);path(3,colour,0);path(1,highlight,-1);
  }
  function glove([x,y],near) {
    const u=Math.round(x)-2,v=Math.round(y)-2;
    g.fillStyle=ink;g.fillRect(u,v,5,5);
    g.fillStyle=near?'#677e92':'#44546b'; g.fillRect(u+1,v+1,3,3);
    g.fillStyle=near?white:steel;g.fillRect(u+1,v+1,3,1);
    g.fillStyle=iron;g.fillRect(u+2,v+3,2,1);
  }
  arm(0,1,4,front,'#9b482b','#e09040');
  g.save();g.rotate(tilt);
  if(slot===5 && length<tool.width){
    const end=Math.min(length,6);
    if(length>end)g.drawImage(tool,0,0,tool.width-6,tool.height,0,-3,length-end,tool.height);
    if(end)g.drawImage(tool,tool.width-end,0,end,tool.height,length-end,-3,end,tool.height);
  }else g.drawImage(tool,Math.round(shift),slot===3?-5:-3);
  g.restore();
  glove(front,false);
  arm(-6,-1,3,rear,'#c45422','#ffad48');
  glove(rear,true);
  g.fillStyle='#ffce6b';g.fillRect(-7,-3,3,1);
  g.restore();
}

export function drawFlight(g,paths,objects,wakes,d,[ox,oy]) {
  g.save();
  g.translate(-ox,oy);g.scale(1,-1);
  for(let i=0;i<wakes.length;i+=3){
    g.fillStyle='#ccf8ffd0';g.fillRect(wakes[i],wakes[i+1],d,d);
  }
  g.globalCompositeOperation='lighter';
  for(let i=0;i<paths.length;i+=8) {
    const [x,y,u,v,kind,t,hit,turn]=paths.subarray(i,i+8);
    g.globalAlpha=Math.max(0,t)*(kind===0?.32:kind===2?.58:.9);
    g.strokeStyle=kind===1?'#fff6cd':'#ffbd65';
    g.lineWidth=Math.max(.55,d*(kind===1?1:.65));
    g.beginPath();g.moveTo(x,y);g.lineTo(u,v);g.stroke();
    if(!hit)continue;
    const r=(turn?6:4)*d*(1.15-t);
    g.fillStyle='#ffbe5c';
    g.fillRect(u-r,v-d*.5,r*2,d);g.fillRect(u-d*.5,v-r,d,r*2);
    g.fillStyle='#fffbe1';g.fillRect(u-d,v-d,2*d,2*d);
  }
  g.globalCompositeOperation='source-over';g.globalAlpha=1;
  for(let i=0;i<objects.length;i+=10) {
    const [,kind,x,y,,,,age,angle,left]=objects.subarray(i,i+10);
    if(!kind)continue;
    g.save();g.translate(x,y);g.rotate(angle);g.scale(d,d);
    if(kind===3){
      g.fillStyle=ink;g.fillRect(-3,-2,6,4);g.fillRect(-2,-3,4,6);
      g.fillStyle='#586680';g.fillRect(-2,-2,4,4);
      g.fillStyle='#e1e9ff';g.fillRect(-1,1,3,1);
      g.fillStyle=left>=0 && (age*10|0)%2?'#ff693a':'#ffd57b';g.fillRect(-2,-1,2,3);
    }else{
      g.fillStyle='#67381c';g.fillRect(-2,-1,4,2);
      g.fillStyle='#fffddc';g.fillRect(-1,0,3,1);
    }
    g.restore();
  }
  g.restore();
}
