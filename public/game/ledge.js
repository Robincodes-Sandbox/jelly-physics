// A sprite can catch above its soles on the corner of a floating bed.
// Let the runner steer clear, then gravity takes it below the shelf.
// Never move the body directly or grant a second jump.
export function ledgeSteering(isBed){
  const halfWidth=13, stillTicks=3;
  // Distances in authored pixels. Let momentum clear the remaining gap.
  const pushPx=3,coastPx=7,maxReleaseTicks=12;
  let direction=0,still=0,release=0;
  let startX;
  return function steer(a,axis,jump){
    const [x,y,vx,vy]=a;
    if(axis!==direction||jump||!axis||a[8]||a[10]>0||!a[5]){
      still=release=0;
      direction=axis;
      return axis;
    }
    if(release>0){
      release--;
      // Leave space for the helmet as the feet drop past the underside.
      const away=(startX-x)*axis;
      if(away<pushPx)return -axis;
      if(away<coastPx&&vx*axis<0)return 0;
      release=0;
      return axis;
    }
    still=a[9]&&vx===0&&vy===0?still+1:0;
    if(still!==stillTicks)return axis;

    const foot=Math.round(y),centre=Math.round(x);
    if(isBed(centre,foot-1)||isBed(centre,foot-2))return axis;
    for(let dx=1;dx<=halfWidth;dx++){
      const side=centre+axis*dx;
      if(!isBed(side,foot+3)&&!isBed(side,foot+9))continue;
      if(isBed(side,foot-14))return axis;
      startX=x;
      release=maxReleaseTicks-1;
      still=0;
      return -axis;
    }
    return axis;
  };
}
