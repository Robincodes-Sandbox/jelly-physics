import {trail} from './trail.js';
import {highlands} from './highlands.js';
import {feelPanel} from './feel.js';
import {panel} from './water.js';
import {reportSound} from './fire.js';
import {caverns} from './caverns.js';
import {generate,width,height,seed} from './world.js';
import {connect} from './engine.js';
import {anchor} from './terrain.js';
import {camera} from './camera.js';
import {stream} from './stream.js';

const byId=id=>document.getElementById(id);
const stage=byId('stage'),message=byId('message');
const sound=reportSound();
const keys=new Set(),touches=new Map();
let pointer,trigger=null,pressed=false,jump=false,slot=3;
const weapons=[...document.querySelectorAll('nav button')];
function choose(n){
  if(n!==slot)pressed=false;
  slot=n;
  weapons.forEach((b,i)=>b.setAttribute('aria-pressed',i+1===slot));
}
choose(slot);
weapons.forEach((b,i)=>b.onclick=()=>choose(i+1));
byId('restart').onclick=()=>location.reload();
const jumping=k=>['KeyW','ArrowUp','Space'].includes(k);
window.onkeydown=e=>{
  if(e.target.closest?.('#tuning,#feel')||e.ctrlKey||e.metaKey||e.altKey)return;
  if(e.code==='Space'||e.code.startsWith('Arrow'))e.preventDefault();
  if(e.repeat)return;
  if(e.code==='KeyR')location.reload();
  if(/^Digit[1-8]$/.test(e.code))choose(Number(e.code.at(-1)));
  keys.add(e.code);
  if(jumping(e.code))jump=true;
};
window.onkeyup=e=>keys.delete(e.code);
for(const b of document.querySelectorAll('[data-key]')){
  b.onpointerdown=e=>{
    b.setPointerCapture(e.pointerId);
    touches.set(e.pointerId,b.dataset.key);
    if(jumping(b.dataset.key))jump=true;
  };
  b.onlostpointercapture=e=>touches.delete(e.pointerId);
}
function point(e){pointer=[e.clientX,e.clientY]}
stage.onpointerdown=e=>{
  if(e.button!==0||trigger!==null)return;
  sound.unlock();
  stage.setPointerCapture(e.pointerId);
  trigger=e.pointerId;
  point(e);
  pressed=true;
};
stage.onpointermove=e=>{if(trigger===null||trigger===e.pointerId)point(e)};
stage.onlostpointercapture=e=>{if(trigger===e.pointerId)trigger=null};
window.onblur=()=>{
  keys.clear();
  touches.clear();
  trigger=pointer=null;
  pressed=jump=false;
};

function error(e){
  console.error(e);
  message.hidden=false;
  message.textContent='Use a WebGPU browser. '+e.message;
}

async function start(){
  const field=byId('field'),fx=byId('fx');
  for(const c of [field,fx])Object.assign(c,{width,height});
  const params=new URLSearchParams(location.search);
  const key=params.has('seed')&&/^\d{1,10}$/.test(params.get('seed'))?Number(params.get('seed'))>>>0:seed;
  const pool=params.has('pool');
  const lab=params.has('record')?window.motionLab:null;
  const world=lab?.world??(pool?{key:seed,spawn:[45,52],beds:[{x:4,end:80,base:4,top:52}]}:
    params.has('classic')?generate(seed):params.has('caves')?caverns(seed):highlands(key));
  const actors=byId('actors');
  const engine=await connect(field,fx,world.key,{actors});
  const survey=anchor(world,engine);
  if(pool){
    engine.spring(88,4);
    const drop=byId('drop');
    drop.hidden=false;
    drop.onclick=()=>{if(engine.block(122,55))drop.disabled=true};
  }
  engine.spawn(world.spawn);
  window.addEventListener('blur',engine.cancel);
  const points=world.climb?[[739,104],[27,250],[730,350]]:[];
  panel(engine.configure);
  feelPanel(engine.tune);
  const quality=byId('quality');
  let high=params.get('quality')!=='low';
  function setQuality(){engine.quality(high);quality.textContent=high?'High':'Low'}
  setQuality();
  quality.onclick=()=>{high=!high;setQuality()};
  const guide=world.climb?trail(byId('route'),byId('fx'),world.branches):null;
  const cam=camera(stage,byId('layer')),backdrop=stream(byId('sky'),world.key,world.arches,engine.solid);
  let previous,owed=0,elapsed=0,simulated=0,player=engine.read().player;
  cam.follow(player,engine.tickMs,engine.framing(player,null,points));
  engine.scene.pose(player);
  if(new URLSearchParams(location.search).has('record')){
    window.measure={overview:()=>{engine.draw(player,slot,true);actors.hidden=true},survey,read:()=>({...engine.read(),...cam.view}),aim:cam.aim};
  }
  message.hidden=true;
  async function frame(now){
    const dt=now-(previous??now),ms=Math.min(80,dt);
    const initial=lab&&engine.read().tick;
    previous=now;
    elapsed+=ms;
    owed=Math.min(owed+ms,3*engine.tickMs);
    const ticks=Math.floor(owed/engine.tickMs);
    owed-=ticks*engine.tickMs;
    for(let i=0;i<ticks;i++){
      const held=new Set([...keys,...touches.values()]);
      const axis=Number(held.has('KeyD')||held.has('ArrowRight'))-Number(held.has('KeyA')||held.has('ArrowLeft'));
      const aim=pointer?cam.aim(pointer,true):[player[0]+(player[4]>=6?-80:80),player[1]+17];
      const prior=engine.read().tick;
      const cmd={axis,aim,jump,slot,pressed,swim:[...held].some(jumping),
        duck:held.has('KeyS')||held.has('ArrowDown'),fire:trigger!==null||pressed};
      if(lab)Object.assign(cmd,lab.input(lab.step++));
      player=engine.advance(1,cmd,false);
      const flashes=engine.flashes();
      for(let i=0;i<flashes.length;i+=2)sound.shot(flashes[i]);
      const [tick,active,,dx,dy]=engine.feedback();
      if(engine.requested()===active&&tick!==prior)slot=active;
      if(active!==slot)weapons.forEach((b,i)=>b.setAttribute('aria-pressed',i+1===active));
      else if(!weapons[slot-1].matches('[aria-pressed=true]'))choose(slot);
      weapons[active-1].style.setProperty('--wait',Math.round((active>=6?engine.kit.wait(tick,active):player[21])*100)+'%');
      pressed=jump=false;
      if(!(player[5]>0)){
        message.hidden=false;
        message.textContent='Down! Press R or tap here to restart';
        message.onclick=()=>location.reload();
        return;
      }
      byId('health').textContent=Math.ceil(player[5])+' HP';
      if(tick!==prior)cam.follow(player,engine.tickMs,engine.framing(player,pointer?aim:null,points));
      else cam.hold();
      engine.scene.pose(player);
      cam.shake([dx,dy]);
      simulated+=engine.tickMs;
      await engine.completed();
    }
    if(elapsed>=1000){
      byId('slow').hidden=simulated/elapsed>=.9;
      elapsed=simulated=0;
    }
    const start=lab&&performance.now();
    const alpha=owed/engine.tickMs,paint=engine.scene.blend(alpha);
    const view=cam.present(alpha,paint.drawn);
    if(!view){requestAnimationFrame(run);return}
    const fresh=!!ticks||!simulated||engine.read().particles>0;
    engine.draw(player,slot,false,alpha,fresh);
    engine.scene.paint(paint,view,engine.feedback()[1]??slot);
    guide?.(player,paint.drawTick);
    byId('limit').hidden=!engine.policy.limited;
    const layers=backdrop(view.left,view.span,view.bottom,view.rise,high,paint.drawTick);
    if(lab)lab.frame({now,dt,steps:engine.read().tick-initial,ticks,alpha,player,cam,stage,engine,field,fx,slot,...paint,layers,actors,overlay:{fresh},shake:cam.shift,renderTime:performance.now()-start});
    requestAnimationFrame(run);
  }
  function run(now){frame(now).catch(error)}
  requestAnimationFrame(run);
}
start().catch(error);
