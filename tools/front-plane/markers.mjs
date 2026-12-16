// ADR 0158. One extra render, no simulation advance. Only the inspector
// chooses candidates. Exclude detached drops from the two support banks.
export function markers(v, read, plain, w, h, d) {
  const tick=v.ticks();
  v.set_inspection(6);
  const overlay=read();
  v.set_inspection(0);
  if(v.ticks()!==tick)throw Error('marker draw advanced the clock');
  const threshold=16*d*d;
  const occupied=i=>plain[i*4+3]>=254;
  const pink=(a,i)=>a[4*i]===255&&a[4*i+1]===0&&Math.abs(a[4*i+2]-145)<=1;
  // Stop the flood as soon as the component clears the drop threshold.
  const patch=new Set();
  function bank(i){
    if(!occupied(i))return false;
    patch.clear();patch.add(i);
    for(const p of patch){
      for(const q of [p-w,p+w,p-1,p+1]){
        if((q===p-1&&p%w===0)||(q===p+1&&q%w===0))continue;
        if(occupied(q))patch.add(q);
      }
      if(patch.size>=threshold)return true;
    }
    return false;
  }
  let seams=0,strands=0,rawSeams=0,rawStrands=0;
  for(let i=w+1;i<w*(h-1)-1;i++){
    if(!pink(overlay,i)||pink(plain,i))continue;
    if(occupied(i)){
      rawStrands++;
      if(bank(i))strands++;
    }else{
      rawSeams++;
      if((bank(i-1)&&bank(i+1))||(bank(i-w)&&bank(i+w)))seams++;
    }
  }
  return {seams,strands,rawSeams,rawStrands};
}
