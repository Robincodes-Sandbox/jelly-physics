export async function record(){
  const {highlands}=await import('./highlands.js');
  const {e,world,tick,pause,survey}=await lab(highlands(487));
  const {camera}=await import('./camera.js');
  const stage=document.body.appendChild(document.createElement('div'));
  stage.style.cssText='position:fixed;top:0;left:0;width:1024px;height:576px;overflow:hidden';
  const layer=stage.appendChild(document.createElement('div')),cam=camera(stage,layer);
  const rows=[],steps=[],visits=new Set();
  let a=e.read().player;
  async function run(axis=0,jump=false,swim=false){
    a=tick({axis,jump,swim});
    if(a[9])visits.add(Math.floor(a[0]/256)+3*Math.floor((a[1]+8)/144));
    cam.follow(a,1000/60);
    e.policy.focus(cam.left,cam.bottom,cam.span,cam.rise);
    const [px,py]=cam.aim([512,288]);
    const miss=Math.hypot(px-cam.left-cam.span/2,py-cam.bottom-cam.rise/2);
    rows.push([axis,+jump,+swim,...[a[0],a[1],a[2],a[3],a[5],a[9],cam.left,cam.bottom,cam.span,cam.rise,cam.zoom,miss].map(n=>+n.toFixed(3))]);
    if(rows.length%6===0)await pause();
  }
  async function walk(x,row){
    const axis=Math.sign(x-a[0]);
    let hold=0;
    for(let i=0;i<550&&(x-a[0])*axis>1;i++){
      const jump=a[9]&&a[1]<row*144+31&&world.pits.some(p=>p.level===row*144&&Math.abs(a[0]-(axis===1?p.right:p.left))<25);
      if(jump)hold=18;
      await run(axis,jump,hold-->0);
    }
    for(let i=0;i<4;i++)await run();
    steps.push([x,...rows.at(-1).slice(3,5)]);
    return Math.abs(x-a[0])<8;
  }
  async function leap(x,top){
    for(let i=0;i<52;i++){
      const delta=x-a[0];
      const axis=Math.abs(delta)<4?0:Math.sign(delta);
      await run(axis,i===0,i<25);
      if(i>10&&a[9])break;
    }
    for(let i=0;i<4;i++)await run();
    steps.push([x,...rows.at(-1).slice(3,5)]);
    return Math.abs(top-a[1])<3;
  }
  const reached=await walk(693,0)&&await leap(738,92)&&await leap(674,140)&&await leap(620,188)
    &&await walk(75,1)&&await leap(30,236)&&await leap(94,284)&&await leap(148,332)&&await walk(728,2);
  const returned=reached&&await walk(40,2)&&await walk(728,1)&&await walk(54,0);
  return {returned,rows,steps,visits:[...visits],reached,intact:survey().changed.length===0};
}
export function check(r,assert){
  console.log(r.steps,r.visits,r.rows.length);
  assert(r.rows.every((a)=>a[14]<.6&&a[3]>a[9]&&a[3]<a[9]+a[11]&&a[4]>=a[10]&&a[4]+34<=a[10]+a[12]));
  assert(r.returned&&r.reached&&r.visits.length===9&&r.intact&&r.rows.every(a=>a[7]>0));
}
