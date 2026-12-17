import {ledgeSteering} from './ledge.js';
import init,{GpuView} from '../viewer/gpu/jp_webgpu.js';
import {drawHeld,drawFlight} from '../viewer/carried.js';
import {width,height,wall} from './world.js';
import {capacity,canPour} from './budget.js';

export async function connect(field,overlay,key){
  await init();
  const v=await GpuView.create_sandbox(field,width-2*wall,height-wall,.0375,.0375,capacity);
  v.game_world(width,height);
  v.game_seed(key);
  v.clear_air(true);
  v.set_lighting(true);
  const ids=Object.fromEntries(JSON.parse(v.materials()).map(m=>[m.name,m.id]));
  const ctx=overlay.getContext('2d');
  let steer;
  const isBed=(x,y)=>{
    const id=v.material_at(x,y);
    return id===ids.sod||id===ids['packed soil'];
  };
  return {
    tickMs:v.tick_s()*1000,
    fill(name,...bounds){
      if(!ids[name])throw Error('Missing terrain material '+name);
      v.paint(ids[name],...bounds);
    },
    matches:(name,x,y)=>v.material_at(x,y)===ids[name],
    spawn([x,y]){
      if(v.spawn_runner(x,y+18)==null)throw Error('Blocked spawn');
      steer=ledgeSteering(isBed);
      v.runner_hose(ids.water);
      v.runner_hose_pressure(120000);
    },
    limits:()=>[v.vmax(),v.substeps(),v.substep_cap()],
    read:()=>({tick:v.ticks(),particles:v.particles(),player:Array.from(v.runner_state())}),
    advance(ticks,{axis,jump,swim,duck,aim,fire,slot}){
      v.sense();
      const allow=slot!==5||canPour(v.particles());
      v.runner_swim(swim);
      for(let i=0;i<ticks;i++){
        const press=jump&&i===0;
        const move=steer(v.runner_state(),axis,press);
        v.runner_input(move,press,duck,...aim,fire&&allow,slot);
        v.step(0,0,false,false,0,0,0,0);
      }
      v.present();
      if(v.failed())throw Error('Physics stopped');
      const a=v.runner_state();
      ctx.clearRect(0,0,width,height);
      drawFlight(ctx,v.runner_paths_v1(),v.runner_objects_v1(),v.runner_wakes_v1(),1,[0,height]);
      if(a[5]>0)drawHeld(ctx,a,1,[0,height]);
      return a;
    }
  };
}
