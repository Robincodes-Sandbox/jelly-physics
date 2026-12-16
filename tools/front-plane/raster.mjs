// Classify the canvas before any backdrop. Native pixels, world y up.
export function sample(s,img,t){
  const {d,w,h,c,dry,top,cx,r,floor}=s;
  const at=(x,y)=>4*((h-y-1)*w+x);
  const gap=x=>Math.max(0,Math.min(w-1,x));
  const changed=i=>Math.max(...[0,1,2,3].map(j=>Math.abs(img[i+j]-dry[i+j])));
  let dryCovered=0,flanks=0,sky=0,crest=0,core=0;
  if(c.kind==='reset')for(let y=5*d;y<h;y++)for(let x=5*d;x<w-5*d;x++)sky+=Number(img[at(x,y)+3]>0);
  let holes=0,exposed=0,above=0,seam=0,area=0,interior=0,wet=0,ghost=0,mismatch=0,mirrored=0;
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
      if(staticTest&&y>=(top+1)*d&&cover)above++;
    }
    if(x>=(cx-r-2)*d&&x<(cx+r+2)*d){
      contour.push(y0/d);crest=Math.max(crest,y0/d);
      if(staticTest)seam=Math.max(seam,Math.abs(Math.max(floor,y0/d)-top));
    }
  }
  if(t===1)s.reference=img;
  // Count covered span rows only when both full shoulders are present.
  let supported=0,missing=0,front=0;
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
        if(backed){supported++;if(!occupied(x,y))missing++}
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
  return {top,core,crest,sky,dryCovered,flanks,front,supported,missing,area,holes,interior,exposed,above,seam,wet,ghost,mismatch,mirrored,bands,
    contour:staticTest||['flow','through','move','pour'].includes(c.kind)?contour:undefined};
}
