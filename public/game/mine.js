// The survey tunnel is cut into the middle ridge. Every occupied pixel
// goes through the same span builder as the rest of the terrain.
export function mine(cells,at,world){
  const put=(x,y,k)=>{cells[at(x,y)]=k};
  for(let x=310;x<453;x++){
    const floor=115+Math.round(2*Math.sin(x/10))+Math.max(0,Math.min(10,Math.floor((360-x)/2)));
    const roof=164+Math.round(2*Math.sin(x/11));
    const shaft=x>=410&&x<451;
    const bottom=100+Math.round(3*Math.sin(x/8)+2*Math.sin(x/3));
    for(let y=bottom;y<174;y++){
      if(y<floor)put(x,y,y+3<floor?3:4);
      if(y>=floor&&(y<roof||shaft))put(x,y,0);
    }
    if(shaft){
      // Recessed bridge. Leave dirt banks on both sides for an exit.
      for(let y=160;y<166;y++)put(x,y,y===165?2:1);
    }
    if(x>=319&&x<358)for(let y=roof;y<173;y++)put(x,y,0);
  }
  for(let x=313;x<449;x++){
    for(let j=0;j<3;j++){
      const y=107+j+Math.round(2*Math.sin(x/6)+Math.sin(x/2));
      if(((x>>2)+j)%6<3&&Math.sin(x/10)>.05)put(x,y,5);
    }
  }
  // A fault of packed sand spans the opening. Two breakable abutments
  // carry it. Removing both allows it to shed its actual cells as grains.
  for(let x=410;x<451;x++)for(let y=160;y<166;y++)put(x,y,6);
  for(const x0 of [406,451])for(let x=x0;x<x0+4;x++)for(let y=160;y<166;y++)put(x,y,1);
  world.fault={from:410,to:451,base:160,top:166};
  // A thin drillable cap hides a second passage beneath the upper trail.
  // The smooth ramp back to the hatch keeps the exit jump below 50 px.
  const [cx,cy]=world.branches[1].entrance;
  for(let x=cx-18;x<468;x++){
    // Include headroom for spoil at the foot of the shaft. The terrace
    // below still needs a full standing corridor under this floor.
    const roof=cy-5+Math.round(Math.sin(x/8));
    const floor=Math.max(250,cy-49-Math.min(6,Math.max(0,Math.floor((x-cx-19)/4))));
    for(let y=floor-9;y<cy;y++){
      if(y<floor)put(x,y,y===floor-3&&x>cx+32&&x%6?5:y<floor-2?3:4);
      else if(y<roof)put(x,y,0);
      else if(x<cx+18)put(x,y,1);
    }
  }
  for(const {x,end,top,step} of world.beds){
    if(!step)continue;
    for(let u=x;u<end;u++)for(let y=top-8;y<top-5;y++)put(u,y,7);
  }
  // Steel angle under the tread keeps a return foothold after a blast.
  for(const {x,end,top,step} of world.beds)if(step){
    for(let u=x;u<end;u++)for(let j=0;j<2;j++)put(u,top-8+j,5);
  }
  // Short timber ends and copper-bearing rock identify the switchbacks.
  for(const [cx,cy] of [[598,33],[142,164],[200,318],[684,307],[85,30]]){
    for(let i=-20;i<21;i++){
      const y=cy+Math.round(4*Math.sin(i/6)+2*Math.sin(i));
      if(i%4&&cells[at(cx+i,y)])put(cx+i,y,5);
    }
  }
  // Basalt chimney at the foot of the eastern shaft. Reveal a vent
  // underground without putting hot matter on the mandatory walking line.
  for(let x=567;x<=590;x++)for(let y=6;y<=32;y++){
    if(cells[at(x,y)])put(x,y,Math.abs(x-578)<=4?1:3);
  }
  // Buried seams open only when the player drills or blasts them.
  world.seams=[
    {x:368,y:173,kind:'water',n:360},
    {x:578,y:24,kind:'lava',n:175},
    {x:203,y:31,kind:'water',n:180}
  ];
  for(const {x,y} of world.seams){
    for(let j=-3;j<=3;j++)for(let i=-10;i<=10;i++){
      if(i*i+7*j*j<100&&cells[at(x+i,y+j)])put(x+i,y+j,1);
    }
  }
}

export function fault(world,v,ids,policy){
  const {from,to,base,top}=world.fault;
  const bridge=ids['packed sand'],soil=ids['packed soil'];
  const seams=world.seams.map(s=>({...s}));
  const w=to-from,size=w*(top-base),live=new Uint8Array(size);
  const supported=new Uint8Array(size),stack=new Uint16Array(size);
  let count=-1,loose=[];
  function inspect(){
    let n=0;
    for(let i=0;i<size;i++){
      live[i]=+(v.material_at(from+i%w,base+Math.floor(i/w))===bridge);
      n+=live[i];
    }
    let edges=0;
    for(let y=base;y<top;y++)for(const x of [from-1,to])edges=edges*2+Number(v.material_at(x,y)===soil);
    const key=n*4096+edges;
    if(key===count)return;
    count=key;
    supported.fill(0);
    let length=0;
    function add(i){
      if(live[i]&&!supported[i]){supported[i]=1;stack[length++]=i}
    }
    for(let y=base;y<top;y++){
      if(v.material_at(from-1,y)===soil)add((y-base)*w);
      if(v.material_at(to,y)===soil)add((y-base+1)*w-1);
    }
    while(length){
      const i=stack[--length];
      if(i%w)add(i-1);
      if(i%w<w-1)add(i+1);
      if(i>=w)add(i-w);
      if(i<size-w)add(i+w);
    }
    loose=[];
    for(let i=size-1;i>=0;i--)if(live[i]&&!supported[i])loose.push(i);
  }
  let t=0;
  return ()=>{
    for(const s of seams){
      if(!s.n||v.material_at(s.x,s.y)===soil)continue;
      // Loose matter can flow across the vent. The engine rejects a solid plug.
      if(policy.pour(ids[s.kind],s.x+.5,s.y+.5,0,s.kind==='lava'?1.5:3))s.n--;
    }
    if(t++%4===0)inspect();
    for(let j=0;j<12&&loose.length;j++){
      const i=loose.at(-1),x=from+i%w,y=base+Math.floor(i/w);
      if(v.material_at(x,y)===bridge&&!policy.release(x,y,bridge,ids.sand,0,0))break;
      loose.pop();
    }
  };
}
