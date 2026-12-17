// Physical streams use the swept tip of the shared two-handed grip.
// A cutter chip costs one fast incident water sample and one debris slot.
export function ordnance(v,policy,ids,solid){
  let next=0,last=-1;
  const rays=[];
  const totals={bursts:0,emitted:0,chips:0};
  const waits=[0,0,0,0,0,0,4,26,1];
  function cut(t){
    while(rays.length&&t-rays[0].tick>26)rays.shift();
    if(!rays.length||t%3||v.copy_tick()<=last)return;
    last=v.copy_tick();
    const particles=v.copy();
    for(let i=0;i<particles.length;i+=5){
      if(particles[i+4]!==ids.water)continue;
      const x=particles[i],y=particles[i+1],u=particles[i+2],w=particles[i+3];
      const speed=Math.hypot(u,w);
      if(speed<8||!rays.some(r=>{
        const dx=x-r.x,dy=y-r.y,age=last-r.tick;
        const along=dx*r.u+dy*r.w;
        return age>=0&&along>=0&&along<=8+age*7.2&&
          Math.abs(dx*r.w-dy*r.u)<3+age*.5&&u*r.u+w*r.w>.88*speed;
      }))continue;
      // Sweep at most one tick. A rock face shields the soil behind it.
      for(let d=.5;d<=speed/(.0375*60);d+=.5){
        const a=Math.floor(x+d*u/speed),b=Math.floor(y+d*w/speed);
        const m=v.material_at(a,b);
        if(!solid.has(m))continue;
        if(m!==ids.sod&&m!==ids['packed soil']&&m!==ids['packed sand'])break;
        if(policy.release(a,b,m,m===ids.sod?ids.turf:m===ids['packed sand']?ids.sand:ids['loose soil'],-u*.13,1-w*.13))totals.chips++;
        return;
      }
    }
  }
  function shoot(t,a,slot,use){
    cut(t);
    if(slot<6||!use||t<next||!a[20]||a[8]||a[5]<=0||a[12]>0)return 0;
    const angle=a[18],u=Math.cos(angle),w=Math.sin(angle);
    const [m,rows,lanes,speed,fan]=slot===6?[ids.lava,4,3,6,.04]:
      slot===7?[ids.gravel,4,7,13,.075]:[ids.water,7,1,16,0];
    let count=0;
    for(let j=0;j<lanes;j++){
      const z=j-(lanes-1)*.5;
      const dir=angle+z*fan;
      for(let i=1;i<=rows;i++){
        const x=a[16]+i*u-z*w,y=a[17]+i*w+z*u;
        if(solid.has(v.material_at(Math.floor(x),Math.floor(y))))break;
        if(policy.pour(m,x,y,Math.cos(dir)*speed,Math.sin(dir)*speed))count++;
      }
    }
    if(count){
      totals.bursts++;
      totals.emitted+=count;
      next=t+waits[slot];
      if(slot===8)rays.push({tick:t,x:a[16],y:a[17],u,w});
    }
    return count;
  }
  function draw(g,h,a,slot,t){
    if(slot<6||a[11]!==5||!a[20])return;
    const colour=slot===6?'#ff672f':slot===7?'#f4d5a3':'#6be6ff';
    g.save();
    g.translate(Math.round(a[16]),Math.round(h-a[17]));
    g.rotate(-a[18]);
    const r=slot===7?4:slot===6?3:2;
    const length=Math.min(11,Math.round(Math.hypot(a[16]-a[14],a[17]-a[15])));
    g.fillStyle='#14192b';g.fillRect(-length,-r,length,r*2);
    g.fillStyle=colour;
    for(let i=2;i<length;i+=3)g.fillRect(-i,-r+1,1,2*r-2);
    if(t<next&&slot!==8){
      g.fillStyle='#fff3ce';g.fillRect(-length,-1,length,2);
    }
    g.restore();
  }
  return {shoot,draw,totals,wait:(t,slot)=>Math.min(1,Math.max(0,next-t)/waits[slot])};
}
