import {height} from './world.js';

// The map only credits a room on landing. Fireflies lead round the
// switchbacks. They are drawn cues and never enter the material budget.
export function trail(label,canvas,branches=[]){
  const g=canvas.getContext('2d'),seen=new Set();
  const path=[[695,58],[740,107],[675,156],[620,201],[78,202],[28,250],[91,298],[147,346],[729,351]];
  const found=new Set();
  let room=-1,won=false;
  label.className='route';
  const grid=label.appendChild(document.createElement('span'));
  const cells=Array.from({length:9},()=>grid.appendChild(document.createElement('i')));
  const status=label.appendChild(document.createElement('span'));
  function update(){
    cells.forEach((cell,i)=>{
      const index=(2-Math.floor(i/3))*3+i%3;
      cell.className=index===room?'here':seen.has(index)?'seen':'';
    });
    status.textContent=won?'Summit reached':seen.size+' / 9 · Reach the summit';
    if(found.size&&!won)status.textContent=seen.size+' / 9 · Secrets '+found.size+' / '+branches.length;
    label.title=status.textContent;
  }
  return (a,tick)=>{
    const [x,y]=a;
    if(a[9]){
      const next=Math.floor(x/256)+3*Math.min(2,Math.floor((y+8)/144));
      if(room!==next){room=next;seen.add(next);update()}
      for(const [i,{secret:[u,v]}] of branches.entries()){
        if(!found.has(i)&&Math.hypot(x-u,y-v)<18){found.add(i);update()}
      }
    }
    // Reach the signal even if its original turf was blasted away.
    if(x>=708&&y>=316&&!won){won=true;update()}
    for(const [i,[u,v]] of path.entries()){
      const end=i===path.length-1;
      if((won&&end)||(Math.abs(u-x)<32&&v>=y-4&&v<y+40))continue;
      const sy=height-v+Math.round(2*Math.sin(tick/26+i));
      const glow=g.createRadialGradient(u,sy,0,u,sy,10);
      glow.addColorStop(0,end?'#ffd181af':'#80ffe68a');glow.addColorStop(1,'#6cfce200');
      g.fillStyle=glow;g.fillRect(u-10,sy-10,20,20);
      g.fillStyle=end?'#ffe081':'#caffea';
      if(end){
        for(let j=-5;j<=5;j++){const r=3-Math.floor(Math.abs(j)*.6);g.fillRect(u-r,sy+j,r*2+1,1)}
      }else{
        for(let j=-3;j<=3;j++)g.fillRect(u+j,sy+Math.abs(j),1,2);
      }
    }
  };
}
