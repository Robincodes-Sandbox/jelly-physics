// The runner owns every launch and both grace windows. Keep a small
// follow-through on intermediate holds without synthesising another press.
export function jumpInput(){
  let held=0,follow=0;
  return (a,edge,down)=>{
    if(a[8]||a[10]>.25||a[5]<=0){
      held=follow=0;
      return [edge,down];
    }
    if(edge){held=0;follow=0}
    if(down)held++;
    else if(held){
      follow=held>=10?2:held>=7?1:0;
      held=0;
    }
    const sustain=down||follow>0&&a[3]>0;
    if(follow)follow--;
    return [edge,sustain];
  };
}
