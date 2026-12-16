// Test-only copies from the live heat and air passes. See heat.wgsl Mat,
// air.rs Air::read and ADR 0052. No changes to the game's bind groups.
const inputs=['heat materials','heat to air','air quantities'];
export function watchTransfers(){
  const buffers=new Map();
  const create=GPUDevice.prototype.createBuffer;
  GPUDevice.prototype.createBuffer=function(desc){
    const b=create.call(this,desc);
    if(inputs.includes(desc.label))buffers.set(desc.label,{b,device:this});
    return b;
  };
  return async function read(){
    const parts=inputs.map(name=>{
      if(!buffers.has(name))throw Error('missing '+name+' buffer');
      return buffers.get(name);
    });
    const {device}=parts[0];
    const enc=device.createCommandEncoder();
    const staging=create.call(device,{size:parts.reduce((sum,{b})=>sum+b.size,0),
      usage:GPUBufferUsage.COPY_DST|GPUBufferUsage.MAP_READ});
    try{
      let offset=0;
      for(const {b} of parts){
        enc.copyBufferToBuffer(b,0,staging,offset,b.size);
        offset+=b.size;
      }
      device.queue.submit([enc.finish()]);
      await staging.mapAsync(GPUMapMode.READ);
      const a=staging.getMappedRange(),m=parts[0].b.size,h=parts[1].b.size;
      const mat=new Float32Array(a,0,m/4),out=new Int32Array(a,m,h/4),air=new Int32Array(a,m+h);
      const n=(air.length-11)/18,kg=mat[7];
      if(!Number.isInteger(n)||n<1||mat.length%28||!(kg>0)||out.length!==16+mat.length/28)
        throw Error('heat or air layout changed '+[n,kg,mat.length,out.length]);
      let steam=0;
      for(let i=4*n;i<5*n;i++)steam+=air[i];
      const tail=air.subarray(-11);
      const whole={},balance={},ratio={};
      for(let i=1;i<mat.length/28;i++){
        const slot=28*i;
        if(!mat[slot+1])continue;
        // Mirror the two Metal f32 reciprocal multiplies in hand_back.
        // Double precision division differs by 2 units for LOW water.
        const f=Math.fround;
        whole[i]=Math.round(f(f(mat[slot]*f(1/mat[slot+1]))*f(1/kg)));
        if(mat[slot+10]>0&&mat[slot+10]<1){
          balance[i]=out[16+i]>>>0;
          ratio[i]=mat[slot+10];
        }
      }
      return {kg,whole,ratio,balance,steam,vent:tail[4],puff:tail[10],boil:out[2]>>>0,fuel:out[1]>>>0};
    }finally{staging.destroy()}
  };
}

// Reconcile one patch at a time. The brush queues particles until the
// first step. Derive its input from the two rectangles in scenes.mjs.
const sum=values=>Object.values(values).reduce((total,x)=>total+x,0);
function stock(f){
  const s={...f.count};
  for(const section of [f.bodies,f.ground])for(const [k,n] of Object.entries(section))s[k]=(s[k]||0)+n;
  return s;
}
export function account(c,d,items,frames){
  const initial=frames[0].input,first=initial.transfer,id=items[c.m].id;
  const expected=c.kind==='contact'?{2:110*d*d,7:100*d*d}:id===46?{}:{[id]:170*d*d};
  const before={...initial,count:expected};
  const product=({7:32,11:2,16:2,38:39})[id];
  const reactive=id>=47&&id<=50;
  const base=stock(before);
  let last=before,boiled=0,vented=0,puffed=0;
  const samples=[];
  for(const f of frames){
    const s=stock(f),q=f.transfer;
    // out[2] is a 32-bit atomic. A HIGH pour can exceed 2^32 in a
    // single tick. The independent sum over gas cells gives the high
    // word. Check the low word and compare both with the liquid debit.
    const gas=q.steam-last.transfer.steam+q.vent-q.puff;
    const wraps=Math.max(0,Math.floor(gas/2**32));
    const emitted=q.boil+wraps*2**32;
    const air=gas-emitted;
    const delta={};
    const prev=stock(last);
    for(const k of new Set([...Object.keys(prev),...Object.keys(s)])){
      const n=(s[k]||0)-(prev[k]||0);
      if(n)delta[k]=n;
    }
    boiled+=emitted;vented+=q.vent;puffed+=q.puff;
    const target={...base};
    let retired=0;
    const faults=[];
    if(product){
      const changed=base[id]-(s[id]||0);
      const owed=first.ratio[id]?Math.round((1-first.ratio[id])*65536):0;
      const balance=(first.balance[id]??0)+changed*owed;
      if(owed&&(balance>>>0)!==q.balance[id])faults.push('phase balance');
      retired=Math.floor(balance/65536)-Math.floor((first.balance[id]??0)/65536);
      target[id]-=changed;
      target[product]=(target[product]||0)+changed-retired;
    }
    const vapour=id===29?29:2;
    const units=first.whole[vapour];
    const debit=f.debited[vapour]||0;
    const missing=(target[vapour]||0)-(s[vapour]||0);
    const matter=missing*units+debit-boiled;
    if(air)faults.push('air');
    if(matter)faults.push('evaporation');
    if(q.fuel||sum(f.debited)!==debit||sum(f.held)||sum(f.solutes))faults.push('other transfer');
    if(id!==46&&q.puff)faults.push('unexpected source');
    if(id===46&&f.t<20&&!q.puff)faults.push('source blocked');
    for(const k of new Set([...Object.keys(target),...Object.keys(s)]))
      if(+k!==vapour&&(s[k]||0)!==(target[k]||0))faults.push('stock '+k);
    const row={t:f.t,delta,wraps,air,matter,retired,boiled,puffed,vented,debit,steam:q.steam,faults};
    if(reactive){
      row.used=base[id]-(s[id]||0);
      row.rock=base[1]-(s[1]||0);
      row.gravel=s[8]||0;
      row.lava=s[7]||0;
      row.melted=f.events.thermite_melted||0;
      row.blasts=f.events.blasts||0;
    }
    samples.push(row);
    last=f;
  }
  return {kg:first.kg,initial:expected,units:first.whole[id],samples};
}
