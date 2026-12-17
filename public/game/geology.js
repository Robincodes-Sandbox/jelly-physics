import {width,height,randomStream} from './world.js';

const names=['','packed soil','sod','rock','packed gravel'];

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
      const tuft=!step&&random()<.26?1:0;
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

  const spans=[],open=new Map(),counts={};
  for(let y=0;y<height;y++){
    for(let x=0;x<width;){
      const k=cells[at(x,y)];
      if(!k){x++;continue}
      let end=x+1;
      while(end<width&&cells[at(end,y)]===k)end++;
      const key=(x*width+end)*5+k;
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
        if(k===3&&above===1)marks.push([u,y,names[k],'#b4a9ad58']);
      }
      x=end;
    }
  }
  return {spans,counts,marks};
}
