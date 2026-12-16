// Read back the two pressure planes and the particle stops used for this step.
// A cell path also clears all four native pixels, including single-pixel spurs.
export function watchMasks(d){
  const labels=['solid cells','solid pixels'], buffers=new Map();
  const create=GPUDevice.prototype.createBuffer;
  GPUDevice.prototype.createBuffer=function(desc){
    const b=create.call(this,desc);
    if(labels.includes(desc.label))buffers.set(desc.label,{b,device:this});
    return b;
  };
  const w=96*d,h=62*d,margin=4,stride=w+2*margin,n=stride*(h+2*margin);
  return async function read(){
    const [{b:cells,device},{b:px}]=labels.map(l=>buffers.get(l));
    if(cells.size!==8*n||px.size!==16*n)throw Error('grid size '+[cells.size,px.size,n]);
    const staging=create.call(device,{size:24*n,usage:GPUBufferUsage.COPY_DST|GPUBufferUsage.MAP_READ});
    try{
      const enc=device.createCommandEncoder();
      enc.copyBufferToBuffer(cells,0,staging,0,cells.size);
      enc.copyBufferToBuffer(px,0,staging,cells.size,px.size);
      device.queue.submit([enc.finish()]);
      await staging.mapAsync(GPUMapMode.READ);
      const data=staging.getMappedRange(),cell=new Uint32Array(data,0,2*n),pixel=new Uint32Array(data,8*n);
      const runs=[];
      for(let y=0;y<h;y++)for(let x=0;x<w;x++){
        const i=x+margin+(y+margin)*stride,j=2*(x+margin)+4*(y+margin)*stride;
        if(x===8*d&&(y===6*d-1||y===6*d)&&!!cell[i] !== (y<6*d))throw Error('floor alignment');
        const bits=(cell[i]?1:0)|(cell[i+n]?2:0)|
          (pixel[j]||pixel[j+1]||pixel[j+2*stride]||pixel[j+2*stride+1]?4:0);
        if(!bits)continue;
        const index=x+y*w,last=runs.at(-1);
        if(last&&last[1]===index&&last[2]===bits)last[1]++;
        else runs.push([index,index+1,bits]);
      }
      return {w,h,runs};
    }finally{staging.destroy()}
  };
}
