import {mine} from './mine.js';
import {width,height,randomStream} from './world.js';

const names=['','packed soil','sod','rock','packed gravel','steel','packed sand','wood','brick'];

// Stamp into one material map first. Contacts, visuals and the count of
// breakable cells then all come from the same disjoint rectangles.
export function geology(world){
  const cells=new Uint8Array(width*height),random=randomStream(world.key+7);
  const marks=[];
  const at=(x,y)=>y*width+x;
  function lens(x,y,r,h,kind){
    for(let v=-h;v<=h;v++){
      const reach=Math.round(r*Math.sqrt(1-(v/(h+.3))**2));
      const start=x-reach+Math.floor(random()*2)+Math.round(v*.35);
      for(let u=start;u<=x+reach+Math.round(v*.35);u++){
        if(u<4||u>=width-4)continue;
        const i=at(u,y+v);
        if(cells[i]===1)cells[i]=kind;
      }
    }
  }
  for(const {x,end,base,top,step} of world.beds){
    const roots=step?3:2+Math.floor(random()*4);
    for(let u=x;u<end;u++){
      const tuft=!step&&random()<.26&&(x<300||x>404)?1:0;
      const depth=roots+Math.floor(random()*3);
      for(let y=base;y<top;y++)cells[at(u,y)]=y>=top-depth?2:1;
      // Rooted tufts stay within the step height. Leave the spawn flat.
      if(tuft&&u>100&&u<645&&u>x&&u<end-1)cells[at(u,top)]=2;
    }
  }
  for(const {x,base,top,step} of world.beds){
    if(step)continue;
    const thickness=top-base;
    if(random()<.21){
      const r=4+Math.floor(random()*10);
      const y=base+Math.floor(random()*Math.max(1,thickness-8));
      lens(x,y,r,Math.ceil(r*.57),3);
      lens(x+3,y+2,r+2,3,4);
    }
    for(let i=0;i<2;i++){
      const y=base+Math.floor(random()*thickness);
      lens(x+i*2,y,1+Math.floor(random()*2),random()<.7?0:1,4);
    }
  }

  // Smooth seeded value noise carves the underside of the next terrace.
  // Restrict edits to a ceiling band outside the protected walking corridor.
  const knots=Array.from({length:160},()=>random());
  function noise(t){
    const i=Math.floor(t),f=t-i;
    return knots[i]+(knots[i+1]-knots[i])*f*f*(3-2*f);
  }
  for(const {x,end,top,base,row,step} of world.beds){
    if(step)continue;
    for(let u=x;u<end;u++){
      const cut=row?Math.floor(10*noise(u/15+row*33)+6*noise(u/6)):0;
      const clay=top-9-Math.floor(noise(u/28)*5);
      for(let y=base;y<top-5;y++){
        const i=at(u,y);
        if(y<base+cut&&y<top-17)cells[i]=0;
        else if(cells[i]===1){
          if(y<=clay&&y>=clay-2&&noise(u/18+y/20)>.43)cells[i]=8;
          else if(y<top-18&&noise(u/11+row*23)+noise(y/9)>(row===0?.88:1.2))cells[i]=3;
        }
      }
    }
  }
  if(world.climb)mine(cells,at,world);
  const spans=[],open=new Map(),counts={};
  for(let y=0;y<height;y++){
    for(let x=0;x<width;){
      const k=cells[at(x,y)];
      if(!k){x++;continue}
      let end=x+1;
      while(end<width&&cells[at(end,y)]===k)end++;
      const key=(x*width+end)*names.length+k;
      const prior=open.get(key);
      counts[names[k]]=(counts[names[k]]||0)+end-x;
      if(prior&&prior[4]===y)prior[4]++;
      else{
        const span=[names[k],x,y,end,y+1];
        spans.push(span);open.set(key,span);
      }
      for(let u=x;u<end;u++){
        const above=cells[at(u,y+1)];
        if(k===2&&!above)marks.push([u,y,names[k],random()<.28?'#c4dd66b0':'#87bd57a8']);
        if(k===5)marks.push([u,y,names[k],random()<.2?'#ffefa1':'#e19343cc']);
        if(k===6&&(!above||y%5===0))marks.push([u,y,names[k],'#ffcb74ad']);
        if(k===7&&(u%8===0||y%3===0))marks.push([u,y,names[k],'#43211c95']);
        if(k===1&&above===2&&random()<.24){
          let px=u;
          for(let j=0;j<10&&cells[at(px,y-j)]===1;j++){
            marks.push([px,y-j,names[k],j<3?'#8e562fc9':'#572d20c7']);
            if(random()<.65)px+=random()<.5?-1:1;
          }
        }
        if(k===8)marks.push([u,y,names[k],'#954d33b0']);
        if(k===3&&above===1)marks.push([u,y,names[k],'#b4a9ad58']);
      }
      x=end;
    }
  }
  if(world.branches){
    const [x,y]=world.branches[1].entrance;
    for(let i=-16;i<17;i++){
      const h=y-1-Math.floor(2*Math.abs(Math.sin(i/4)));
      marks.push([x+i,h,names[1],'#351c29',true]);
      if(i%4===0)marks.push([x+i,h+1,names[1],'#ffce78',true]);
    }
  }
  for(const s of world.seams||[]){
    const hot=s.kind==='lava';
    for(let j=-3;j<=3;j++)for(let i=-10;i<=10;i++){
      if(i*i+7*j*j>=100)continue;
      const bright=random()<.12||i===0&&j===0;
      marks.push([s.x+i,s.y+j,names[1],hot?(bright?'#ffdf86':'#ff6622c9'):(bright?'#93fff4':'#148aaaaf'),true]);
    }
  }
  return {spans,counts,marks};
}
