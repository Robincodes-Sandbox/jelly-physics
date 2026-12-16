// Classify the canvas before any backdrop. Native pixels, world y up.
export function sample(s,img,t){
  const {d,w,h,c,dry,top,cx,r,floor}=s;
  const at=(x,y)=>4*((h-y-1)*w+x);
  const gap=x=>Math.max(0,Math.min(w-1,x));
  const changed=i=>Math.max(...[0,1,2,3].map(j=>Math.abs(img[i+j]-dry[i+j])));
  let dryCovered=0,flanks=0,sky=0,crest=0,core=0;
  if(c.kind==='reset')for(let y=5*d;y<h;y++)for(let x=5*d;x<w-5*d;x++)sky+=Number(img[at(x,y)+3]>0);
  const stray=[];
  let roofPaint=0,holes=0,exposed=0,above=0,seam=0,area=0,interior=0,wet=0,ghost=0,mismatch=0,mirrored=0;
  if(c.kind==='change'&&c.m==='steam')for(let i=3;i<img.length;i+=4)sky+=Number(img[i]>dry[i]);
  const staticTest=['bank','fixed','geometry','layer','drain'].includes(c.kind);
  const contour=[];
  const height=(c.shape==='ceiling'?Math.max(85,top+8):Math.min(65,Math.max(40,top+8)))*d;
  for(let x=8*d;x<184*d;x+=1){
    let y0=0;
    for(let y=floor*d;y<height;y++){
      const i=at(x,y),opaque=img[i+3]>=240;
      const solid=dry[i+3]>=240;
      const change=changed(i);
      const cover=opaque&&(!solid||change>0);
      if(opaque)area++;
      // The full-depth ceiling is a negative control, including when
      // the reservoir rises above it. It must retain its original colour.
      if(c.shape==='ceiling'&&y>=85*d&&y<90*d&&x>=60*d&&x<132*d&&!s.open){
        if(change>0)roofPaint++;
        continue;
      }
      if(y===floor*d&&cover&&(x===50*d||x===145*d))flanks++;
      if(solid&&cover&&y<(top-2)*d&&x>=(cx-r)*d&&x<(cx+r)*d)dryCovered++;
      if(cover)y0=y+1;
      if(x>=(cx-1)*d&&x<(cx+2)*d&&y>=16*d&&y<19*d&&solid)core++;
      if(!s.open&&Math.abs(x/d-cx)<r&&cover)wet++;
      if(c.op==='mirror'){
        const z=at(w-1-x,y);
        if((img[z+3]>=240)!==opaque)mirrored++;
      }
      if(s.reference&&img[i+3]!==s.reference[i+3])mismatch++;
      if(x<(cx-r)*d||x>=(cx+r)*d)continue;
      if(c.kind==='drain'&&t>=8&&change>3)ghost++;
      if(staticTest&&y<(top-2)*d){
        interior++;
        if(!opaque)holes++;
        if(solid&&!cover)exposed++;
      }
      if(staticTest&&y>=(top+1)*d&&cover){
        above++;
        if(stray.length<8)stray.push([x,y,dry[i+3],...img.slice(i,i+4)]);
      }
    }
    if(x>=(cx-r-2)*d&&x<(cx+r+2)*d){
      contour.push(y0/d);crest=Math.max(crest,y0/d);
      const expected=c.shape==='ceiling'&&top>=85&&top<=90&&!s.open?85:top;
      if(staticTest)seam=Math.max(seam,Math.abs(Math.max(floor,y0/d)-expected));
    }
  }
  if(t===1)s.reference=img;
  // Count covered span rows only when both full shoulders are present.
  let supported=0,missing=0,front=0,partial=0,detached=0,backedHoles=0;
  const gaps={translucent:0,open:0,detached:0,enclosed:0};
  const mid=Math.round(s.v.runner_state()[0]??cx*d);
  if(['move','flow','through','pour','fuzz','edit','change','contact'].includes(c.kind)&&mid>18*d&&mid<w-18*d){
    const occupied=(x,y)=>img[at(x,y)+3]>=240;
    for(let y=12*d;y<34*d;y++){
      let backed=true;
      for(const side of [-1,1])for(let k=14*d;k<17*d;k++)
        if(!occupied(mid+side*k,y)||!occupied(mid+side*k,y+2*d))backed=false;
      for(let x=mid-10*d;x<mid+10*d;x++){
        const i=at(x,y);
        if(occupied(x,y)&&changed(i)>3)front++;
        if(backed){
          supported++;
          if(!occupied(x,y)){
            missing++;
            // Keep the original flag. Distinguish a transparent sample
            // from open sky and a true hole bounded above and below.
            if(img[i+3]>0)gaps.translucent++;
            else{
              let below=false,above=false;
              for(let j=1;j<=4*d;j++){
                below ||= occupied(x,y-j)&&occupied(x,y-j-1);
                above ||= occupied(x,y+j)&&occupied(x,y+j+1);
              }
              if(!above)gaps.open++;
              else if(!below)gaps.detached++;
              else gaps.enclosed++;
            }
            if(img[i+3]>0)partial++;
            else if(!occupied(x,Math.max(0,y-3*d)))detached++;
            else backedHoles++;
          }
        }
      }
    }
  }
  const colour=(x,y)=>{
    const sum=[0,0,0];
    for(let dy=0;dy<3*d;dy++)for(let dx=0;dx<3*d;dx++){
      const i=at(gap(Math.round(x*d)+dx),Math.round(y*d)+dy);
      for(let k=0;k<3;k++)sum[k]+=img[i+k];
    }
    return sum.map(n=>Math.round(n/(9*d*d)));
  };
  const bands=[16,25].map(y=>[colour(cx-1,y),colour(60,y)]);
  return {top,core,crest,sky,roofPaint,stray,dryCovered,flanks,front,supported,missing,gaps,partial,detached,backedHoles,area,holes,interior,exposed,above,seam,wet,ghost,mismatch,mirrored,bands,
    contour:staticTest||['flow','through','move','pour'].includes(c.kind)?contour:undefined};
}

// Count physical samples first. Look for an opaque raster sample in a
// one-native-pixel neighbourhood independently of the shoulder heuristic.
// The chamber and runner can move so the flux gates stay in world space.
export function transport({w,h,d,c},{b,raw,np,play},img){
  const gate=c.kind==='flow'?11:c.shape==='runner'?10:25;
  const bands=Array.from({length:3},()=>({n:0,visible:0,blank:0,over:0,forward:0,back:0}));
  for(let j=0;j<np;j++){
    const i=raw+48*j;
    const x=b.getFloat32(i,true)/play,y=b.getFloat32(i+4,true)/play;
    const pos=c.side*(x-96),vx=c.side*b.getFloat32(i+8,true);
    const a=bands[pos>=gate?2:pos<=-gate?0:1];
    a.n++;a.over+=Number(y>=34);
    a.forward+=Math.max(vx,0);a.back+=Math.max(-vx,0);
    const u=Math.floor(x*d),v=h-1-Math.floor(y*d);
    let ink=false;
    scan:for(let dy=-1;dy<=1;dy++)for(let dx=-1;dx<=1;dx++){
      if(u+dx<0||u+dx>=w||v+dy<0||v+dy>=h)continue;
      const alpha=img[4*((v+dy)*w+u+dx)+3];
      if(alpha)ink=true;
      if(alpha>=240){a.visible++;break scan}
    }
    if(!ink)a.blank++;
  }
  for(const a of bands){
    a.forward=+a.forward.toFixed(4);a.back=+a.back.toFixed(4);
  }
  return {bandsAtGate:bands};
}
