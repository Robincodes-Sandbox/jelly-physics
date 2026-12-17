// Scenery on the rear wall. Treads, ore and the deck remain actual cells.
export function landmarks(c,w,left,bottom,rise,tick,solid){
  c.save();
  c.translate(0,144+bottom*144/rise);
  c.scale(1,-144/rise);
  const box=(x,y,a,b,colour)=>{c.fillStyle=colour;c.fillRect(Math.floor(x)-left,Math.floor(y),a,b)};
  function beam(x,y,u,v,colour,size=2){
    const n=Math.max(Math.abs(x-u),Math.abs(y-v),1);
    for(let i=0;i<=n;i++)box(x+(u-x)*i/n,y+(v-y)*i/n,size,size,colour);
  }
  function lantern(x,y){
    const light=c.createRadialGradient(x-left,y,0,x-left,y,19);
    light.addColorStop(0,'#ffbc5199');light.addColorStop(1,'#ff991100');
    box(x-19,y-19,38,38,light);
    box(x-3,y-4,7,9,'#241e2a');box(x-2,y-3,5,6,'#ec832d');
    box(x-1,y-2,3,5,'#ffef95');box(x-4,y+4,9,1,'#995e36');
  }
  for(const [x,y,d,h] of [[631,188,1,85],[136,332,-1,53]]){
    if(x<left-138||x>left+w+138)continue;
    const tip=x+d*h;
    c.globalAlpha=.56;
    for(const offset of [-11,-3]){
      box(x+offset*d,y-50,4,103,'#352b36');
      box(x+offset*d,y-50,1,103,'#906048');
    }
    beam(x-10*d,y+19,x+29*d,y+50,'#583d38',4);
    beam(x-15*d,y+51,tip,y+51,'#714535',5);
    beam(x-15*d,y+55,tip,y+55,'#c6814c',1);
    for(let i=0;i<h;i+=12)beam(x+i*d,y+43,x+(i+7)*d,y+51,'#594048');
    box(tip,y-95,1,148,'#393040');
    box(tip-6,y+49,13,12,'#2b2734');box(tip-4,y+51,9,8,'#97583c');
    box(tip-2,y+53,5,4,'#392838');
    box(x+13*d,y+26,1,23,'#493440');c.globalAlpha=1;lantern(x+13*d,y+24);
    for(const [u,v] of [[x+45*d,y-48],[x+110*d,y-96]]){
      if(!solid(u,v-7))continue;
      beam(u-13,v-7,u,v-23,'#55363a',3);beam(u+13,v-7,u,v-23,'#55363a',3);
      const base=y-144;
      if(d<0){
        // Splayed trestles on the high switchback.
        for(const side of [-1,1]){
          beam(u,v-22,u+side*17,base,'#402f3b',4);
          beam(u,v-22,u+side*17,base,'#85553e',1);
        }
        const half=Math.ceil(17*(1-16/(v-22-base)));
        beam(u-half,base+16,u+half,base+16,'#664339');
        continue;
      }
      box(u-1,base,4,v-7-base,'#49333c');box(u,base,1,v-7-base,'#936444');
      for(let k=base+12;k<v-10;k+=23)box(u-2,k,6,2,'#282336');
    }
  }
  for(const x of [408,453])if(solid(x,162)){
    box(x-2,112,4,53,'#543739');box(x,112,1,52,'#a16939');
    beam(x,144,x+(x===408?12:-12),159,'#61423e',2);
  }
  if(left+w>680){
    const mast=732;
    box(mast-2,310,4,85,'#493243');box(mast-1,310,1,85,'#ac6a46');
    beam(705,322,732,365,'#55384b');beam(753,323,732,365,'#55384b');
    for(let i=0;i<27;i++){
      const j=Math.round(2*Math.sin(i*.31-tick/16));
      box(mast-i-1,376+j+Math.floor(i/4),1,14-Math.floor(i/2),i%9<6?'#c83c32':'#912e35');
      box(mast-i-1,389+j-Math.floor(i/4),1,1,'#ffbf69');
    }
    lantern(mast,398);
  }
  c.restore();
}
