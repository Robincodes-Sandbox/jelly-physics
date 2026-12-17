import {painter} from './paint.js';
import {defaults as initialFeel,motion} from './feel.js';
import {fault} from './mine.js';
import {camera} from './camera.js';
import {ordnance} from './ordnance.js';
import {nozzle,defaults} from './water.js';
import {actions} from './actions.js';
import {feedback} from './fire.js';
import {jumpInput} from './jump.js';
import {lavaSpring} from './spring.js';
import {ledgeSteering} from './ledge.js';
import init,{GpuView} from './gpu/jp_webgpu.js';
import {drawHeld,drawFlight} from '../viewer/carried.js';
import {width,height,wall} from './world.js';
import {capacity,budget} from './budget.js';

export async function connect(field,overlay,key,{manualFocus=false,actors}={}){
  await init();
  const v=await GpuView.create_sandbox(field,width-2*wall,height-wall,.0375,.0375,capacity);
  if(actors)v.view_history(18000,true);
  v.game_world(width,height);
  v.game_seed(key);
  v.clear_air(true);
  let high=true,feel=initialFeel,blast=false;
  function framing(a,aim,points){
    let clear=0;
    for(const dx of [-48,0,48])for(const dy of [56,80,104]){
      if(!isBed(Math.floor(a[0]+dx),Math.floor(a[1]+dy)))clear++;
    }
    return {settings:feel,open:clear/9,aim,points,blast};
  }
  function tune(settings){
    if(!v.runner_motion_v1(motion(settings)))throw Error('Invalid runner profile');
    feel=settings;
  }
  // Region admission keeps the original fixed window regardless of visual tuning.
  const regionView=camera(null,null,true),regionSettings={...initialFeel,windowPx:6,look:27,aimLead:16,springX:90,
    lookDown:38,speedZoom:.17,blastZoom:.13,zoomTime:190};
  function quality(on){
    high=on;
    v.set_lighting(on);
    v.set_smoothing(on);
  }
  quality(true);
  const materials=JSON.parse(v.materials());
  const solid=new Set(materials.filter(m=>m.family==='solid').map(m=>m.id));
  const ids=Object.fromEntries(materials.map(m=>[m.name,m.id]));
  const ctx=overlay.getContext('2d');
  const policy=budget({
    init:(...args)=>v.control_regions(...args),activity:(...args)=>v.control_activity(...args),
    release:(...args)=>v.control_release(...args),
    read:()=>v.control_read(),emit:(...args)=>v.control_emit(...args)
  });
  const effects=feedback(),kit=ordnance(v,policy,ids,solid);
  const scene=actors&&painter(actors,v,kit,effects);
  let flashes=[],pull,relief=[];
  let mineStep,steer,controlJump,spring,lastStock=-1;
  const spray=nozzle();
  let water=defaults;
  function configure(settings){
    water=settings;
    v.control_motion(ids.water,settings.drag,settings.full);
  }
  configure(defaults);
  const jet=(a,aim)=>{
    if(!a[20]||a[8]||a[5]<=0)return;
    const angle=Math.atan2(aim[1]-a[15],aim[0]-a[14]);
    return spray((...args)=>policy.pour(ids.water,...args),water,a[16],a[17],angle);
  };
  const isBed=(x,y)=>{
    const id=v.material_at(x,y);
    return solid.has(id);
  };
  return {
    scene,solid:isBed,quality,tune,framing,completed:()=>v.completed(),
    tickMs:v.tick_s()*1000,
    fill(name,...bounds){
      if(!ids[name])throw Error('Missing terrain material '+name);
      v.paint(ids[name],...bounds);
    },
    fault(world){mineStep=fault(world,v,ids,policy)},
    relief(marks){relief=marks.map(([x,y,name,tint,important])=>[x,y,ids[name],tint,important])},
    matches:(name,x,y)=>v.material_at(x,y)===ids[name],
    spawn([x,y]){
      if(v.spawn_runner(x,y+18)==null)throw Error('Blocked spawn');
      tune(feel);
      pull=actions();
      steer=ledgeSteering(isBed);
      controlJump=jumpInput();
      v.runner_hose(ids.water);
      v.runner_hose_pressure(120000);
    },
    spring(x,y){
      v.paint(ids.rock,x-8,y,x,y+61);
      v.paint(ids.rock,x+80,y,x+84,y+24);
      v.paint(ids.rock,x+153,y,x+160,y+48);
      v.paint(ids.lava,x,y,x+80,y+20);
      spring=lavaSpring((...args)=>v.control_port(...args),ids.lava,{x,y,crust:ids.basalt});
    },
    block:(x,y)=>v.body(ids.steel,x,y,32,28,new Uint8Array(32*28).fill(1)),
    flashes:()=>flashes,
    cancel:()=>pull.cancel(),
    requested:()=>pull.requested,
    feedback:()=>[v.ticks(),pull.slot,pull.frozen,...pull.offset(feel)],
    kit,configure,policy,ids,copy:()=>v.copy(),
    objects:()=>v.runner_objects_v1(),
    // Do not keep feeding the GPU stale contacts on a slow frame.
    ready(){
      if(v.ticks()-v.copy_tick()<=5)return true;
      v.sense();
      if(v.failed())throw Error(v.failed());
      return v.ticks()-v.copy_tick()<=5;
    },
    limits:()=>[v.vmax(),v.substeps(),v.substep_cap()],
    read:()=>({tick:v.ticks(),particles:v.particles(),player:Array.from(v.runner_state())}),
    advance(ticks,{axis,jump,swim,duck,aim,fire,pressed=false,slot},present=true){
      if(ticks!==1)throw Error("Submit one fixed tick at a time");
      flashes=[];blast=false;
      const command=pull.begin(v.ticks(),v.runner_state(),{jump,aim,fire,pressed,slot},feel);
      if(!command)return v.runner_state();
      ({jump,aim,slot}=command);
      v.sense();
      if(spring&&v.copy_tick()>lastStock){
        lastStock=v.copy_tick();
        spring(v.copy());
      }
      for(let i=0;i<ticks;i++){
        policy.begin();
        mineStep?.();
        const a=v.runner_state();
        const [press,sustain]=controlJump(a,jump&&i===0,swim);
        v.runner_swim(sustain);
        const move=steer(a,axis,press);
        const use=command.use;
        const shot=use&&slot<5&&a[12]<=0&&policy.event(slot===3?512:32,slot===3?210:48);
        v.runner_input(move,press,duck,...aim,shot,Math.min(5,slot));
        v.step(0,0,false,false,0,0,0,0);
        const grip=v.runner_state();
        if(!grip[20])pull.blocked();
        if(use&&slot===5)jet(grip,aim);
        const n=kit.shoot(v.ticks(),grip,slot,use);
        if(n&&(slot!==8||v.ticks()%6===0))flashes.push(slot,n);
        if(v.runner_events_ready())flashes.push(...effects.add(v.ticks(),v.take_runner_events_v1()));
        if(flashes.length)pull.fired(v.ticks()-1);
        if(v.has_explosive_fx()){
          const fx=v.take_explosive_fx();
          for(let j=0;j<fx.length;j+=6)if(fx[j]===1){
            blast||=Math.hypot(grip[0]-fx[j+1],grip[1]+18-fx[j+2])<=110;
            pull.blast(grip,fx[j+1],fx[j+2],feel);
            effects.burst(v.ticks(),fx[j+1],fx[j+2]);
          }
        }
      }
      const a=v.runner_state();
      regionView.follow(a,1000/60,{settings:regionSettings});
      if(!manualFocus)policy.focus(regionView.left,regionView.bottom,regionView.span,regionView.rise);
      if(present)this.draw(a,slot);
      if(v.failed())throw Error('Physics stopped');
      return a;
    },
    draw(a,slot,overview=false,phase=1,refresh=true){
      if(scene)v.view_phase(phase);
      if(refresh)v.present();
      ctx.clearRect(0,0,width,height);
      for(const [x,y,m,tint,important] of relief){
        if(!high&&!important)continue;
        if((!overview&&(Math.abs(a[0]-x)>240||Math.abs(a[1]-y)>185))||v.material_at(x,y)!==m)continue;
        ctx.fillStyle=tint;
        ctx.fillRect(x,height-y-1,1,1);
      }
      if(scene)return;
      drawFlight(ctx,v.runner_paths_v1(),v.runner_objects_v1(),v.runner_wakes_v1(),1,[0,height]);
      if(a[5]>0){
        drawHeld(ctx,a,1,[0,height]);
        kit.draw(ctx,height,a,pull.slot??slot,v.ticks());
      }
      effects.draw(ctx,v.ticks(),height);
    }
  };
}
