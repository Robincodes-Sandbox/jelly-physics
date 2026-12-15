// Sandbox player and background joints. The simulation supplies positions and collision masks.
import { enabled } from './flags.js';
import { contactEffects,enableAudio } from './play-contact.js';
import { followCamera } from './play-camera.js';
import { playFeedback } from './play-feedback.js';
import { feedback } from './play-tuning.js';
import { drawHeld, drawFlight } from './carried.js';
const modes = ['release', 'pin', 'pivot', 'motor', 'hammer', 'catapult'];
const labels = ['Release', 'Pin', 'Pivot', 'Motor', 'Hammer', 'Catapult'];
const notes = {
  player: 'Click to place your player. Esc returns to tools.',
  drone: 'Click in open air. Drones hover, then dive at the player.',
  walker: 'Click above ground. Walkers chase the player along solid surfaces.',
  platform: 'Click to drop a wooden beam. Pause to add a pin before it falls.',
  pin: 'Click a piece to lock it here. The pin stays with its fragment.',
  pivot: 'Click a piece to let it swing from this point.',
  release: 'Click a mounted part or isolated drawing to free it.',
  motor: 'Click a piece to drive it around this point.',
  hammer: 'Click to place a motor and hammer. Leave room to turn.',
  catapult: 'Load the left cup with gravel. Press Launch to throw it.',
};
const buttons = ['Pistol','Shotgun','Grenade launcher','Auto','Hose'];
const $ = id => document.getElementById(id);
const keys = new Set();
const effects=contactEffects();
export function heldFrame(menu){
  if(!player)return false;
  if(menu || panelOpen() || modals() || document.querySelector('#radial,#mob-tour,.drop-btn[aria-expanded="true"],#setup-pop:not([hidden])')){
    releaseScene();jump=pending=false;keys.clear();
    return true;
  }
  return effects.holding();
}
const line = (el, text) => { if(el.textContent !== text) el.textContent = text; };
let view, canvas, layer, ctx, d, origin, playing, player, pending, fire, jump, slot=1, selected, lastKind;
let mounts = [], active = false;
let relayout,lastSlot;
const panelOpen=()=>$('slot-pick')&&(!$('slots').hidden||!$('play-help-panel').hidden);
const panels=[['slot-pick','slots'],['play-help','play-help-panel']];
function panel(id){
  if(!$('slot-pick'))return;
  for(const [button,target] of panels){
    $(target).hidden=id!==target;
    $(button).setAttribute('aria-expanded',String(target===id));
  }
}
for(const [button,id] of panels){
  $(button)?.addEventListener('click',e=>{panel($(id).hidden?id:null);e.currentTarget.blur();});
}
$('play-pause')?.addEventListener('click',e=>{$('pause').click();e.currentTarget.blur();});
addEventListener('pointerdown',e=>{
  if(panelOpen()&&!e.target.closest?.('#runner-hud')){e.stopPropagation();panel(null);}
},true);
let camera;
let aim=null, scenePointer=null, cues=playFeedback(), pointed=false;
export function ownsPointer(id){return playing && scenePointer===id;}
function releaseScene(){
  fire=false;
  scenePointer=null;
}
const modals = () => !$('ask').hidden || !!document.querySelector('dialog[open], .jp-m-bg');
const config = kind => document.querySelector('#blob-options [data-'+kind+']');

export function options(panel,kind) {
  panel.querySelector('[data-drive-row]').hidden = !['hammer','motor'].includes(kind);
  panel.querySelector('[data-start-pin]').hidden = kind!=='platform';
  const el=panel.querySelector('[data-help]');
  el.hidden = !notes[kind];
  line(el, notes[kind] || '');
  if(lastKind!==kind) { setPlaying(false); lastKind=kind; }
}
export function install(v, surface, width, height, x0, y0, density, fit) {
  relayout=null;lastSlot=null;
  setPlaying(false);
  relayout=fit;view=v; canvas=surface; d=density; origin=[x0,y0+height];
  active=playing=player=fire=jump=pending=false;
  aim=null; prior=selected=null; keys.clear(); mounts=[]; slot=1;
  $('runner-hud').hidden=$('joint-hud').hidden=true;
  $('work-player').hidden=!enabled('player') || !v?.entities_supported();
  $('work-light').hidden=!v || !enabled('lighting');
  camera=null;
  if(!v) return;
  camera=followCamera(surface,width,height,d,origin);
  const picker=$('runner-material');
  const available=JSON.parse(v.materials()).filter(m=>v.runner_pourable(m.id));
  picker.replaceChildren(...available.map(m=>new Option(m.name,m.id,false,m.name==='water')));
  picker.onchange=()=>picker.blur();
  const pressure=$('hose-strength');
  pressure.value='6';
  pressure.oninput=()=>{
    const text=pressure.value+' kPa';
    line($('hose-reading'),text);
    pressure.setAttribute('aria-valuetext',text);
    v.runner_hose_pressure(Number(pressure.value)*1000);
  };
  pressure.onpointerup=()=>pressure.blur();
  pressure.oninput();
  layer=document.createElement('canvas');
  layer.width=width; layer.height=height;
  layer.className='over workshop';
  surface.parentElement.append(layer);
  ctx=layer.getContext('2d');
  ctx.imageSmoothingEnabled=false;
  surface.addEventListener('lostpointercapture',e=>{
    if(ownsPointer(e.pointerId))releaseScene();
  });
  v.set_lighting($('work-light').getAttribute('aria-pressed')==='true');
}
function setFollow(on){
  camera?.enable(on);
  const button=$('follow-camera');
  if(button){
    button.setAttribute('aria-pressed',String(on));
    button.textContent=on?'Show full room':'Follow player';
  }
}
$('follow-camera')?.addEventListener('click',e=>{
  if(playing)setFollow(!camera?.active());
  panel(null);
  e.currentTarget.blur();
});
export function following(){return camera?.active();}
export function isPlaying() { return !!playing; }
export function setPlaying(on) {
  if(on && !enabled('player'))return;
  if(on&&!playing){aim=null;pointed=false;cues=playFeedback();}
  if(!on)effects.clear();
  const changed=playing!==on;
  if(!on)setFollow(false);
  playing=on;
  panel(null);
  document.body.classList.toggle('play-controls',!!on);
  if(changed&&relayout)relayout();
  releaseScene();
  jump=pending=false; keys.clear();
  $('play-toggle').textContent=on?'Tools':'Play';
  $('runner-hud').classList.toggle('playing',!!on);
}
export function place(kind,x,y,wood) {
  if(!view || !notes[kind])return false;
  const drive=kind==='catapult' ? 1 : Number(config('spin').value);
  const strength=kind==='catapult' ? 1 : Number(config('strength').value);
  let id;
  if(kind==='player'){
    id=view.spawn_runner(x,y);
    if(id!=null) {$('hose-strength').oninput();player=true;slot=1;aim=[x+40*d,y];setPlaying(true);}
  }else if(kind==='drone' || kind==='walker'){
    id=view.spawn_robot(kind==='drone'?1:0,x,y);
  }else if(kind==='platform'){
    id=view.platform(Math.round(x-34*d),Math.round(y-3*d),68*d,6*d,wood,config('pinned').checked);
  }else{
    id=view.workshop_place(modes.indexOf(kind),x,y,drive,strength);
  }
  if(id!=null && (kind==='platform'||modes.includes(kind)))selected=id;
  line(config('help'),id==null ? (['pin','motor','pivot','release'].includes(kind)?'Pick a loose body or isolated drawing.':'Needs more open space.') : notes[kind]);
  document.activeElement?.blur();
  return true;
}
function drive(cycle=false) {
  if(selected==null || !view)return;
  view.set_drive(selected,Number($('work-speed').value),Number($('work-power').value),cycle);
}
function switchSlot(n) {
  slot=n;
  if(lastSlot===n)return;
  lastSlot=n;
  if($('slot-pick')){
    const label=n===3&&document.body.classList.contains('phone')?'Launcher':buttons[n-1];
    line($('slot-pick'),n===5&&document.body.classList.contains('phone')?'Hose ▾':n+' '+label+(n===5?'':' ∞')+' ▾');
    document.body.classList.toggle('hose-controls',n===5);
    if(playing)relayout?.();
  }
  $('runner-material').hidden=$('hose-power').hidden=slot!==5;
  for (const btn of $('slots').children) btn.classList.toggle('on',Number(btn.value)===slot);
}
for(const [i, name] of buttons.entries()) {
  const b=document.createElement('button');
  b.textContent=(i+1)+' '+name;
  b.value=i+1;
  b.onclick=()=>{ if(!playing)setPlaying(true);switchSlot(i+1);panel(null);b.blur(); };
  $('slots').append(b);
}
$('play-toggle').onclick=()=>{setPlaying(!playing);$('play-toggle').blur();};
$('work-speed').oninput=()=>drive();
$('work-power').oninput=()=>drive();
$('launch').onclick=()=>{drive(true);$('launch').blur();};
$('joint-close').onclick=()=>{selected=null;};
function lighting(on) {
  $('work-light').setAttribute('aria-pressed',String(on));
  line($('work-light'),on ? 'Light on' : 'Light off');
  view?.set_lighting(on);
  view?.present();
}
lighting(enabled('lighting') && new URLSearchParams(location.search).get('light')!=='0');
$('work-light').onclick=()=>{
  lighting($('work-light').getAttribute('aria-pressed')!=='true');
  $('work-light').blur();
};
function press(k){
  keys.add(k);
  if(['KeyW','ArrowUp','Space'].includes(k))jump=true;
}
for(const b of document.querySelectorAll('[data-motion]')){
  b.onpointerdown=e=>{b.setPointerCapture(e.pointerId); press(b.dataset.motion);};
  b.onlostpointercapture=()=>keys.delete(b.dataset.motion);
}
window.addEventListener('blur',()=>{releaseScene();jump=pending=false;keys.clear();});
const controls=['KeyA','KeyD','ArrowLeft','ArrowRight','ArrowUp','ArrowDown','KeyW','KeyS','Space','Escape','Digit1','Digit2','Digit3','Digit4','Digit5'];
addEventListener('keydown',e=>{
  if(!playing||(e.code==='Space' && $('pause').getAttribute('aria-pressed')==='true')||!controls.includes(e.code)||e.metaKey||e.ctrlKey||e.altKey||modals()||e.target.closest?.('input,textarea,select'))return;
  e.preventDefault();e.stopImmediatePropagation();
  if(e.repeat)return;
  if(e.code==='Escape'){if(panelOpen())panel(null);else setPlaying(false);}
  else if(e.code.startsWith('Digit')){panel(null);switchSlot(Number(e.code.at(-1)));}
  else press(e.code);
},true);
addEventListener('keyup',e=>keys.delete(e.code),true);
export function takePointer(e,x,y,mode,kind) {
  if(!view || e.button!==0 || e.shiftKey || e.altKey)return false;
  if(playing){
    if(scenePointer!==null)return true;
    enableAudio();
    scenePointer=e.pointerId;
    canvas.setPointerCapture(scenePointer);
    fire=pending=pointed=true;
    aim=[x,y];
    return true;
  }
  const pin=mounts.find(m=>Math.hypot(m[2]-x,m[3]-y)<5*d);
  if(pin && mode==='blob' && !['pin','release','pivot','motor'].includes(kind)) {selected=pin[0]; return true;}
  return false;
}
export function input(pointer,ticks) {
  if(!player || !view)return;
  if(playing && pointer.sampled && (fire || (pointer.inside && !pointer.touch))){
    aim=[pointer.x,pointer.y];
    pointed=true;
  }
  if(!aim || !pointed){
    const r=view.runner_state();
    aim=[r[0]+(r[4]>=6?-1:1)*feedback.ahead*d,r[1]+feedback.hand*d];
  }
  const held=(a,b)=>keys.has(a)||keys.has(b);
  const axis=Number(held('KeyD','ArrowRight'))-Number(held('KeyA','ArrowLeft'));
  view.runner_swim(playing && (held('KeyW','ArrowUp')||keys.has('Space')));
  if(slot===5)view.runner_hose(Number($('runner-material').value));
  view.runner_input(axis,jump,held('KeyS','ArrowDown'),...aim,playing && (fire||pending),slot);
  if(ticks)jump=pending=false;
}
let prior=null;
function displayJoint(m) {
  $('joint-hud').hidden=!m;
  if(!m) {prior=null;return;}
  const [id,kind,,,,spin,speed,power,torque,load,heat,burnt,left,damage]=m;
  const driven=kind>=3;
  $('drive-row').hidden=!driven;
  $('launch').hidden=kind!==5;
  $('launch').disabled=!!burnt||left>0||speed===0;
  $('work-speed').disabled=$('work-power').disabled=!!burnt;
  if(prior!==id) {
    $('work-speed').min=kind===5?'0':'-1';
    $('work-speed').value=speed;
    $('work-power').value=power;
    prior=id;
  }
  line($('pin-name'),burnt?(driven?'Burnt out':'Broken arm'):labels[kind]);
  line($('work-reading'),driven? Math.round(load*100)+'% load · '+Math.round(heat*100)+'% heat · '+Math.round(torque)+' Nm':Math.round(spin*9.55)+' rpm');
  $('work-heat').value=heat;
  $('work-heat').hidden=!driven;
  $('work-reading').title='Strain '+Math.round(damage*100)+'%';
}
export function draw(){
  if(!view)return;
  const pins=enabled('machinery')?view.mounts():[], a=enabled('player')?view.runner_state():[];
  if(!active && !a.length && !pins.length)return;
  const paths=view.runner_paths_v1(), objects=view.runner_objects_v1(), wakes=view.runner_wakes_v1();
  mounts=[];
  for(let i=0;i<pins.length;i+=14) mounts.push(pins.subarray(i,i+14));
  displayJoint(mounts.find(m=>m[0]===selected));
  active=!!(a.length||pins.length||paths.length||objects.length||wakes.length);
  ctx.clearRect(0,0,layer.width,layer.height);
  const dot=(x,y,r,col)=>{
    ctx.beginPath();ctx.arc(x-origin[0],origin[1]-y,r*d,0,2*Math.PI);ctx.fillStyle=col;ctx.fill();
  };
  for(const [id,kind,x,y,,,,,,,heat,burnt] of mounts){
    dot(x,y,id===selected?4:3,'#10141d');
    dot(x,y,id===selected?3:2,burnt?'#79585a':heat>.65?'#ff5735':kind===1?'#e3ebfc':kind===2?'#59ebce':'#ffc44a');
    dot(x,y,1,'#182338');
  }
  drawFlight(ctx,paths,objects,wakes,d,origin);
  if(!player && a.length)slot=a[11];
  player=!!a.length;
  $('runner-hud').hidden=!player;
  if(!player || a[5]<=0) { if(playing)setPlaying(false); if(!player)return; }
  const [x,y,,,frame,hp,fireTime,air,trapped]=a;
  const hurt=fireTime>0 || air>2;
  line($('hp'),hp<=0?'Down · place again':(trapped?'Trapped':fireTime>0?'Burning':air>1?'Low air':'HP')+' '+Math.ceil(hp));
  $('play-toggle').disabled=hp<=0;
  $('hp-fill').style.width=hp+'%';
  $('hp-fill').style.backgroundColor=hurt?'#ff7e4e':'#9de668';
  if(!playing)slot=a[11];
  switchSlot(slot);
  $('runner-hud').style.setProperty('--wait',Math.round(a[21]*100)+'%');
  const cover=view.runner_cover();
  if(hp>0){
    // Clip just the hands and carried artwork in bands of equal transmittance.
    if(!cover.some(Boolean))drawHeld(ctx,a,d,origin);
    else for(let i=0,j;i<cover.length;i=j){
      for(j=i+1;j<cover.length && cover[j]===cover[i];j++);
      if(cover[i]>=1)continue;
      ctx.save();
      ctx.beginPath();
      ctx.rect(0,origin[1]-Math.round(y)-(j-12)*d,layer.width,(j-i)*d);
      ctx.clip();
      ctx.globalAlpha=1-cover[i];
      drawHeld(ctx,a,d,origin);
      ctx.restore();
    }
  }
  if(playing && hp>0){
    camera?.draw(a,view.ticks());
    effects.action(a,fire||pending);
    cues.update(view,effects,canvas.parentElement.parentElement,d,layer,a[11]===5);
    cues.paint(ctx,d,origin,pointed?aim:null,fire||pending);
    effects.paint(ctx,d,origin,a,view.ticks());
  }
  if((hurt || hp<100) && cover[45]<0.94){
    const u=x-origin[0]-10*d,v=origin[1]-y-40*d;
    ctx.fillStyle='#12131a';ctx.fillRect(u,v,20*d,2*d);
    ctx.fillStyle=hurt?'#ff6f49':'#96e47e';ctx.fillRect(u,v,hp*0.2*d,d);
  }
}
