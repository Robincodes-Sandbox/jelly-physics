const held=new Set(['single','bank','fixed','drain','layer','geometry','edit','fuzz']);
const lengths={single:4,bank:6,fixed:6,reset:3,flow:36,through:60,drain:9,layer:6,geometry:6,pour:42,change:42,contact:45,edit:9,fuzz:12,move:60};

async function object(s){
  const {v,d,c:{shape,m,op},ids}=s;
  const cx=s.cx;
  const ring=shape==='ring'||shape==='saved'||shape==='nested'||shape==='legacy';
  const rect=(x,y,w,h,name='wood')=>{
    if(!v.body(ids[name],x*d,y*d,w*d,h*d,new Uint8Array(w*h*d*d).fill(1)))throw Error('body refused');
  };
  if(ring||shape==='vessel'){
    if(!v.paint_vessel_world(ring?0:1,ids.rock,cx*d,23*d,11*d,3*d))throw Error('wall refused');
    if(shape==='nested')rect(cx-3,19,6,6);
    if(shape==='saved'||shape==='legacy'){
      const bytes=await s.snap();
      if(shape==='legacy')s.legacy(v,bytes,s.c);
      else v.load_setup_snapshot(bytes);
    }
  }else if(shape==='runner'){
    const y=op==='land'?70:30;
    if(v.spawn_runner(cx*d,y*d)==null)throw Error('player refused');
  }else if(shape==='chamber'){
    if(v.spawn_gelatin(cx*d,45*d,ids.honey)==null)throw Error('chamber refused');
  }else if(shape==='blob'){
    s.blob=v.spawn_blob(cx*d,27*d);
    if(s.blob==null)throw Error('blob refused');
  }else if(shape==='placed'){
    if(v.platform((cx-11)*d,12*d,22*d,22*d,ids.brick,true)==null)throw Error('pinned platform refused');
  }else if(shape==='stack'){
    rect(cx-9,12,18,12);rect(cx-9,24,18,12);
  }else if(shape==='gap'){
    rect(cx-11,12,10,24);rect(cx+1,12,10,24);
  }else if(shape==='wall'){
    s.paint(s.c.kind==='fixed'?m:'rock',85,12,107,40);
  }else if(shape==='wide'){
    rect(5,12,182,16,'brick');
  }else if(shape==='ceiling'){
    s.paint('rock',60,85,132,90);
    if(v.platform(85*d,63*d,22*d,22*d,ids.wood,true)==null)throw Error('ceiling body refused');
  }else if(shape!=='none'){
    const size=shape==='pixel'?1:shape==='two'?2:22;
    rect(cx-Math.floor(size/2),op==='fall'?66:12,size,22,shape==='staves'?'barrel staves':shape==='boards'?'crate boards':'wood');
  }
}

function banks(s,m,y,top){
  const {cx,r,paint,open}=s;
  if(top<=y)return;
  // Follow the measured outside of the object, including a rounded
  // creature and the space below it. Never seed a closed cavity.
  if(s.c.kind==='geometry'&&!open&&s.c.shape!=='wide'){
    const {d,v,ids,dry,w,h}=s;
    for(let j=y*d;j<top*d;j++){
      let left=184*d,right=8*d;
      for(let x=8*d;x<184*d;x++)if(dry[4*((h-1-j)*w+x)+3]>=240){
        left=Math.min(left,x);right=x+1;
      }
      if(left>right)v.paint(ids[m],8*d,j,184*d,j+1);
      else{
        if(left>8*d)v.paint(ids[m],8*d,j,left,j+1);
        if(right<184*d)v.paint(ids[m],right,j,184*d,j+1);
      }
    }
    return;
  }
  if(s.c.shape==='wide'){paint(m,8,y,184,top);return}
  if(open){paint(m,8,y,184,top);return}
  if(['ring','saved','legacy','nested'].includes(s.c.shape)){
    const {d,v,ids}=s;
    for(let j=y*d;j<top*d;j++){
      const dx=Math.ceil(Math.sqrt(Math.max(0,(11*d)**2-(j-23*d)**2)));
      v.paint(ids[m],8*d,j,cx*d-dx,j+1);
      v.paint(ids[m],cx*d+dx+Number(dx>0),j,184*d,j+1);
    }
    return;
  }
  const cap=({pixel:34,two:34,stack:36,wall:40,ceiling:85,blob:44,chamber:76,runner:52})[s.c.shape]??34;
  if(top>cap){
    paint(m,8,Math.max(y,cap),184,top);
    if(y>=cap)return;
    top=cap;
  }
  if(cx-r>8)paint(m,8,y,cx-r,top);
  if(cx+r<184)paint(m,cx+r,y,184,top);
}
export async function scene(s){
  const {v,d,c,open,paint,snap}=s;
  const {kind,m,shape,op,level}=c;
  s.length=op==='sleep'?690:lengths[kind];
  s.cx=shape==='edge'?15:96;
  s.r=({pixel:1,two:1,runner:13,chamber:27,blob:16,wide:103})[shape]||12;
  s.floor=shape==='ceiling'?63:12;
  s.top=s.floor+(({touch:1,half:12,deep:32})[level]??12);
  if(kind==='reset'){
    // The runner schedules this immediately after the reactive scene.
    s.dry=new Uint8Array(s.w*s.h*4);
    return;
  }
  paint('rock',4,4,188,12);
  if(kind==='move'&&op==='exit')paint('rock',118,12,184,21);
  if(!open&&kind!=='single'&&op!=='insert'&&!(kind==='through'&&shape==='runner'))await object(s);
  // Flush pending stamp changes before taking the dry reference.
  for(let i=0;i<(shape==='runner'&&op!=='land'?12:1);i++)await s.step();
  s.dry=s.image();
  if(kind==='single'){
    paint(m,68,12,124,40);
  }else if(kind==='through'){
    const x=c.side>0?40:122;
    const bottom=c.contrast==='clear'?102:12;
    paint(m,x,bottom,x+30,bottom+20);
    await s.step();
    // Snapshot reload does not carry actors. Set the velocity before
    // placing the actor, preserving identical source positions.
    s.loadPulse(v,await snap(),c);
    if(!open&&shape==='runner')await object(s);
  }else if(kind==='flow'){
    // A horizontal pulse straddles the rim. Its lower half meets the
    // obstacle, the upper half can pass over it in the physical plane.
    const x=c.side>0?60:110;
    const bottom=c.contrast==='clear'?78:23;
    paint(m,x,bottom,x+22,bottom+30);
    await s.step();
    const pulse=await snap();
    if(!open&&c.contrast==='terrain')s.legacy(v,pulse,c);
    s.loadPulse(v,pulse,c);
  }else if(kind==='pour'){
    const x=op==='onto'?88:65;
    paint(m,x,71,x+16,92);
  }else if(kind==='move'){
    if(op==='sleep')paint(m,8,12,184,43);
    else if(op==='exit')paint(m,8,12,118,26);
    else paint(m,8,12,184,op==='swim'?58:op==='crawl'?17:26);
  }else if(kind==='change'||kind==='contact'){
    const temp={ice:30,snow:30,lava:350,'molten glass':350,'liquid nitrogen':10,water:160,steam:30};
    if(kind==='change'&&m in temp)v.set_spawn_temperature(temp[m]);
    const top=kind==='contact'?24:31;
    // Use a small patch beside the wall so reactive runs remain bounded.
    if(m!=='steam'){paint(m,79,14,84,top);paint(m,109,14,114,top)}

    if(kind==='contact'){paint('water',79,24,84,35);paint('water',109,24,114,35)}
  }else if(kind==='edit'&&op==='insert'){
    paint(m,8,12,184,24);
  }else if(kind==='layer'){
    banks(s,m,12,22);banks(s,c.upper,22,32);s.top=32;
  }else if(kind==='drain'){
    s.top=12;
  }else if(shape==='wide'){
    paint(m,6,28,186,28+(s.top-s.floor));s.floor=28;s.top+=16;
  }else {
    banks(s,kind==='fixed'?'water':m,s.floor,s.top);
  }
  v.set_hold_matter(held.has(kind));
}

export async function advance(s,t){
  const {v,d,c,open,paint,erase}=s;
  const {kind,shape,op,m}=c;
  const lift=top=>{banks(s,m,s.top,top);s.top=top};
  if(kind==='drain'){
    if(t===1)lift(24);
    if(t===3)lift(43);
    if(t===6){
      v.set_hold_matter(false);
      if(open)erase(5,12,187,100);
      else {erase(5,12,85,100);erase(107,12,187,100);erase(85,34,107,100)}
      s.top=12;
    }
  }
  if(kind==='geometry'&&t===3){
    if(c.change==='raise')lift(s.top+4);
    if(c.change==='lower'){
      const y=Math.max(s.floor,s.top-5);
      v.set_hold_matter(false);
      // Remove the entire cap, including the portion above an object.
      for(let j=y*d;j<s.top*d;j++){
        let l=184*d,r=8*d;
        for(let x=8*d;x<184*d;x++)if(s.dry[4*((s.h-1-j)*s.w+x)+3]>=240){l=Math.min(l,x);r=x+1}
        // The shader's translucent rim is still part of the solid eraser
        // target. Use the physical side length for this held 48 px cube.
        if(shape==='chamber'&&!open&&j>=21*d&&j<69*d){l=72*d;r=120*d}
        if(l>r)v.erase(8*d,j,184*d,j+1);
        else{v.erase(8*d,j,l,j+1);v.erase(r,j,184*d,j+1)}
      }
      s.top=y;
    }
  }
  if(kind==='edit'){
    if(t===2)s.saved=s.last;
    if(op==='dig'&&t===3){v.set_hold_matter(false);erase(43,16,69,30)}
    if(op==='insert'&&t===1)v.set_hold_matter(false);
    if(op==='insert'&&t===2&&!open)await object(s);
    if(op==='insert'&&t===5){v.load_setup_snapshot(s.saved);v.set_hold_matter(true)}
    if(op==='undo'&&t===3)lift(37);
    if(op==='undo'&&t===5){v.load_setup_snapshot(s.saved);s.top=24}
    if(op==='reload'){
      if(t===1)v.set_hold_matter(false);
      if(t===4)v.load_setup_snapshot(s.last);
    }
    if(op==='pause'&&t>=2&&t<=5)return 0;
    if(op==='speed'){v.set_hold_matter(false);return (t+1)%2}
  }
  if(kind==='fuzz'&&t%2===1){
    const e=c.edits[(t-1)/2];
    if(e==='r')lift(s.top+5);
    if(e==='e'||e==='d'){v.set_hold_matter(false);erase(30,e==='d'?15:12,54,50)}
    if(e==='l')lift(s.top+2);
    if(e==='p')return 0;
  }
  if(kind==='move'){
    if(!open&&shape==='runner')v.runner_input(({stand:0,crouch:0,walk:0.5})[op]??1,
      t===7&&(op==='jump'||op==='exit'),op==='crouch',160*d,40*d,false,1);
    if(!open&&op==='drag'&&t>0&&t<=6)s.moveBody(v,s.last,c);
    if(!open&&op==='eject'&&t===2)s.moveBody(v,s.last,c);
    if(op==='sleep'&&t===650)paint('water',32,60,40,66);
  }
  if(kind==='geometry'&&t===4)v.set_hold_matter(true);
  if(kind==='change'&&m==='steam')s.steam=t<20;
  if(kind==='change'&&t===1)v.set_spawn_temperature(NaN);
  if(kind==='change'&&t<30){
    const sign={ice:1,snow:1,lava:-1,'molten glass':-1,'liquid nitrogen':1,water:1}[m];
    if(sign)v.warm(96*d,103*d,48*d,sign);
  }
  if(kind==='change'&&t===5&&['gunpowder','c4','nitroglycerin','thermite'].includes(m))
    v.spark_world(81*d,19*d,6*d);
  return 1;
}
