// Keep one early landing press for eight ticks. Observe the runner's
// own launch before replaying anything, so its grace window wins.
export function jumpInput(){
  let queued=0,held=0,follow=0;
  return (a,edge,down)=>{
    if(a[8]||a[10]>.25||a[5]<=0){
      queued=held=follow=0;
      return [edge,down];
    }
    if(a[3]>0)queued=0;
    const land=queued>0&&a[9]&&a[3]<=0;
    if(land||edge)queued=0;
    if(edge&&!a[9]&&a[3]<0)queued=9;
    else if(queued)queued--;
    // Preserve the short tap. A deliberate hold gets up to two ticks
    // of follow-through to soften the cut on medium jumps.
    if(edge||land){held=0;follow=0}
    if(down)held++;
    else if(held){
      follow=held>=10?2:held>=7?1:0;
      held=0;
    }
    const sustain=down||follow>0&&a[3]>0;
    if(follow)follow--;
    return [edge||land,sustain];
  };
}
