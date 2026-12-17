// The first eight fields follow runner_motion_v1 (ADR 0171). Off keeps
// the solver's six-pixel safety sweep and the ordinary dry gravity.
export const controls={
  grace:['Coyote time',5,1,12,1,' ticks'],
  buffer:['Early jump',8,1,12,1,' ticks'],
  tap:['Short jump',28,14,48,1,' px'],
  corner:['Helmet clearance',4,1,6,1,' px'],
  descent:['Faster descent',1.25,1.05,1.8,.05,'×',1],
  apex:['Apex hang',2,1,4,1,' ticks'],
  fall:['Fall limit',330,240,360,5,' px/s'],
  reach:['Catch a landing',3,1,4,1,' px'],
  swap:['Queue weapon',4,1,8,1,' ticks'],
  fire:['Queue shot',4,1,8,1,' ticks'],
  level:['Level pistol',1.5,.5,3,.25,'°'],
  stop:['Blast pause',2,1,4,1,' ticks'],
  windowPx:['Camera window',1,1,20,1,' px'],
  look:['Travel lead',9,6,48,1,' px'],
  aimLead:['Aim lead',10,4,30,1,' px'],
  platform:['Landing lock',9,3,18,1,' px'],
  springX:['Horizontal damping',65,65,260,5,' ms'],
  springY:['Vertical damping',85,50,190,5,' ms'],
  lookDown:['Fall preview',36,4,44,1,' px'],
  speedZoom:['Speed zoom',.18,.05,.25,.01,''],
  openZoom:['Open space zoom',.05,.01,.12,.01,''],
  blastZoom:['Blast zoom',.12,.04,.2,.01,''],
  zoomTime:['Zoom damping',260,80,400,10,' ms'],
  edge:['Ease at bounds',16,4,32,1,' px'],
  attract:['Landmark pull',8,2,20,1,' px'],
  shake:['Blast shake',1.5,.25,3,.25,' px']
};
export const defaults=Object.fromEntries(Object.entries(controls).map(([k,d])=>[k,d[1]]));
export const motion=s=>Float32Array.of(s.grace,s.buffer,s.tap,s.corner,s.descent,s.apex,s.fall,s.reach);
export const kickTicks=4,shakeTicks=9,blastRangePx=110;

export function feelPanel(apply){
  const form=document.querySelector('#feel'),open=document.querySelector('#assist');
  const key='high-meadow-feel-v1';
  let saved={};
  try{saved=JSON.parse(localStorage.getItem(key))||{}}catch{}
  const reduced=document.createElement('input'),label=document.createElement('label');
  reduced.type='checkbox';reduced.name='reduced';reduced.checked=!!saved.reduced;
  label.append(reduced,' Reduced motion');
  form.append(label);
  const fields=[];
  for(const [name,[text,value,min,max,step,unit,off=0]] of Object.entries(controls)){
    const row=document.createElement('div'),label=document.createElement('label');
    const box=document.createElement('input'),slider=document.createElement('input'),out=document.createElement('output');
    Object.assign(box,{type:'checkbox',checked:saved[name]!==off,name:name+'On'});
    Object.assign(slider,{type:'range',min,max,step,name,value:saved[name]>=min?saved[name]:value});
    slider.setAttribute('aria-label',text);
    label.append(box,text);
    row.append(out,label,slider);
    form.append(row);
    fields.push(reset=>{
      if(reset){box.checked=true;slider.value=value}
      slider.disabled=!box.checked;
      out.textContent=box.checked?slider.value+unit:'Off';
      return [name,box.checked?slider.valueAsNumber:off];
    });
  }
  function sync(reset){
    const values=Object.fromEntries(fields.map(read=>read(reset)));
    if(reset)reduced.checked=false;
    values.reduced=reduced.checked;
    apply(values);
    try{localStorage.setItem(key,JSON.stringify(values))}catch{}
  }
  form.oninput=()=>sync(false);
  form.onreset=e=>{e.preventDefault();sync(true)};
  form.onsubmit=e=>e.preventDefault();
  function show(on){
    if(on&&!document.querySelector('#tuning').hidden)document.querySelector('#close').click();
    form.hidden=!on;
    open.setAttribute('aria-expanded',on);
    if(!on)open.focus();
  }
  open.onclick=()=>show(form.hidden);
  form.querySelector('[type=button]').onclick=()=>show(false);
  document.querySelector('#settings').addEventListener('click',()=>{if(!form.hidden)show(false)});
  window.addEventListener('keydown',e=>{if(e.key==='Escape'&&!form.hidden)show(false)});
  sync(false);
}
