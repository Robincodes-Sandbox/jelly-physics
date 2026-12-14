// Sandbox player and background joints. The simulation supplies positions and collision masks.
const modes = ['release', 'pin', 'pivot', 'motor', 'hammer', 'catapult'];
const labels = ['Release', 'Pin', 'Pivot', 'Motor', 'Hammer', 'Catapult'];
const notes = {
  player: 'Click to place your player. Esc returns to tools.',
  platform: 'Click to drop a wooden beam. Pause to add a pin before it falls.',
  pin: 'Click a piece to lock it here. The pin stays with its fragment.',
  pivot: 'Click a piece to let it swing from this point.',
  release: 'Click a mounted part or isolated drawing to free it.',
  motor: 'Click a piece to drive it around this point.',
  hammer: 'Click to place a motor and hammer. Leave room to turn.',
  catapult: 'Load the left cup with gravel. Press Launch to throw it.',
};
const buttons = ['Pistol','Shotgun','Grenade launcher'];
const $ = id => document.getElementById(id);
const keys = new Set();
const line = (el, text) => { if(el.textContent !== text) el.textContent = text; };
let view, canvas, layer, ctx, d, origin, playing, player, pending, fire, jump, slot=1, selected, lastKind;
let mounts = [], active = false;
let aim = [0,0];
const modals = () => !$('ask').hidden || !!document.querySelector('dialog[open]');
const config = kind => document.querySelector('#blob-options [data-'+kind+']');

export function options(panel,kind) {
  panel.querySelector('[data-drive-row]').hidden = !['hammer','motor'].includes(kind);
  panel.querySelector('[data-start-pin]').hidden = kind!=='platform';
  const el=panel.querySelector('[data-help]');
  el.hidden = !notes[kind];
  line(el, notes[kind] || '');
  if(lastKind!==kind) { setPlaying(false); lastKind=kind; }
}
export function install(v, surface, width, height, x0, y0, density) {
  setPlaying(false);
  view=v; canvas=surface; d=density; origin=[x0,y0+height];
  active=playing=player=fire=jump=pending=false;
  prior=selected=null; keys.clear(); mounts=[]; slot=1;
  $('runner-hud').hidden=$('joint-hud').hidden=true;
  $('work-player').hidden=!v?.entities_supported();
  $('work-light').hidden=!v;
  if(!v) return;
  layer=document.createElement('canvas');
  layer.width=width; layer.height=height;
  layer.className='over workshop';
  surface.parentElement.append(layer);
  ctx=layer.getContext('2d');
  ctx.imageSmoothingEnabled=false;
  surface.addEventListener('lostpointercapture',()=>{fire=false;});
  v.set_lighting($('work-light').getAttribute('aria-pressed')==='true');
}
export function isPlaying() { return !!playing; }
export function setPlaying(on) {
  playing=on;
  fire=jump=pending=false; keys.clear();
  $('play-toggle').textContent=on?'Tools · Esc':'Play';
  $('runner-hud').classList.toggle('playing',!!on);
}
export function place(kind,x,y,wood) {
  if(!view || !notes[kind])return false;
  const drive=kind==='catapult' ? 1 : Number(config('spin').value);
  const strength=kind==='catapult' ? 1 : Number(config('strength').value);
  let id;
  if(kind==='player'){
    id=view.spawn_runner(x,y);
    if(id!=null) {player=true;slot=1;aim=[x+40*d,y];setPlaying(true);}
  }else if(kind==='platform'){
    id=view.platform(Math.round(x-34*d),Math.round(y-3*d),68*d,6*d,wood,config('pinned').checked);
  }else{
    id=view.workshop_place(modes.indexOf(kind),x,y,drive,strength);
  }
  if(id!=null && kind!=='player')selected=id;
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
  for (const btn of $('slots').children) btn.classList.toggle('on',Number(btn.value)===slot);
}
for(const [i, name] of buttons.entries()) {
  const b=document.createElement('button');
  b.textContent=(i+1)+' '+name;
  b.value=i+1;
  b.onclick=()=>{ setPlaying(true);switchSlot(i+1);b.blur(); };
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
lighting(new URLSearchParams(location.search).get('light')!=='0');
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
window.addEventListener('blur',()=>{fire=jump=pending=false;keys.clear();});
const controls=['KeyA','KeyD','ArrowLeft','ArrowRight','ArrowUp','ArrowDown','KeyW','KeyS','Space','Escape','Digit1','Digit2','Digit3'];
addEventListener('keydown',e=>{
  if(!playing||(e.code==='Space' && $('pause').getAttribute('aria-pressed')==='true')||!controls.includes(e.code)||e.metaKey||e.ctrlKey||e.altKey||modals()||e.target.closest?.('input,textarea,select'))return;
  e.preventDefault();e.stopImmediatePropagation();
  if(e.repeat)return;
  if(e.code==='Escape')setPlaying(false);
  else if(e.code.startsWith('Digit'))switchSlot(Number(e.code.at(-1)));
  else press(e.code);
},true);
addEventListener('keyup',e=>keys.delete(e.code),true);
export function takePointer(e,x,y,mode,kind) {
  if(!view || e.button!==0 || e.shiftKey || e.altKey)return false;
  if(playing){canvas.setPointerCapture(e.pointerId);fire=pending=true;aim=[x,y];return true;}
  const pin=mounts.find(m=>Math.hypot(m[2]-x,m[3]-y)<5*d);
  if(pin && mode==='blob' && !['pin','release','pivot','motor'].includes(kind)) {selected=pin[0]; return true;}
  return false;
}
export function input(pointer,ticks) {
  if(!player || !view)return;
  if(pointer.inside)aim=[pointer.x,pointer.y];
  const held=(a,b)=>keys.has(a)||keys.has(b);
  const axis=Number(held('KeyD','ArrowRight'))-Number(held('KeyA','ArrowLeft'));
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
  const pins=view.mounts(), a=view.runner_state(), fx=view.runner_fx();
  mounts=[];
  for(let i=0;i<pins.length;i+=14) mounts.push(pins.subarray(i,i+14));
  displayJoint(mounts.find(m=>m[0]===selected));
  if(!active && !a.length && !pins.length && !fx.length)return;
  active=!!(a.length||pins.length||fx.length);
  ctx.clearRect(0,0,layer.width,layer.height);
  const dot=(x,y,r,col)=>{
    ctx.beginPath();ctx.arc(x-origin[0],origin[1]-y,r*d,0,2*Math.PI);ctx.fillStyle=col;ctx.fill();
  };
  for(const [id,kind,x,y,,,,,,,heat,burnt] of mounts){
    dot(x,y,id===selected?4:3,'#10141d');
    dot(x,y,id===selected?3:2,burnt?'#79585a':heat>.65?'#ff5735':kind===1?'#e3ebfc':kind===2?'#59ebce':'#ffc44a');
    dot(x,y,1,'#182338');
  }
  for(let i=0;i<fx.length;i+=4){
    const [x,y,kind,t]=fx.subarray(i,i+4);
    if(t>0){
      ctx.globalAlpha=t/0.14;
      dot(x,y,(1-ctx.globalAlpha)*(kind===3?19:6)+1,'#ffbe58');
      ctx.globalAlpha=1;
    }else{
      dot(x,y,kind===3?3:1.6,'#30192e');
      dot(x,y,kind===3?2:1,kind===3?'#ffb548':'#fff6a6');
    }
  }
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
  const cy=y+(frame%6===5?10:14)*d;
  const angle=Math.atan2(cy-aim[1],aim[0]-x);
  if(hp>0){
    ctx.save();ctx.translate(x-origin[0],origin[1]-cy);ctx.rotate(angle);ctx.scale(d,d);
    // Colour-coded arcade tool with a bright tip. The hands are in the frame.
    ctx.fillStyle='#151522';ctx.fillRect(5,-slot,8+2*slot,slot*2+1);
    ctx.fillStyle='#536579';ctx.fillRect(6,1-slot,3,slot*2-1);
    ctx.fillStyle=['','#87edff','#ffc260','#a68dfb'][slot];ctx.fillRect(9,1-slot,3+2*slot,slot*2-1);
    ctx.restore();
  }
  if(hurt || hp<100){
    const u=x-origin[0]-10*d,v=origin[1]-y-40*d;
    ctx.fillStyle='#12131a';ctx.fillRect(u,v,20*d,2*d);
    ctx.fillStyle=hurt?'#ff6f49':'#96e47e';ctx.fillRect(u,v,hp*0.2*d,d);
  }
}
