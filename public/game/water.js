// One runner is 36 design pixels high. Change the actual nozzle and the
// initial speed, keeping the solver's metre and player clock fixed.
export const defaults={width:1,speed:6.5,drag:.1,full:.9};
export const original={width:3,speed:12,drag:0,full:3};
export const controls=[
  ['width','Jet width',1,3,1,' px'],
  ['speed','Launch speed',3,14,.5,' m/s'],
  ['drag','Water drag',0,4,.1,' /s'],
  ['full','Time before settling',.15,3,.05,' s']
];

export function nozzle(){
  let fraction=0;
  return (emit,settings,x,y,angle,d=1)=>{
    const u=Math.cos(angle),w=Math.sin(angle);
    const columns=settings.width*d;
    const speed=settings.speed;
    fraction+=speed*d/(.0375*60);
    const rows=Math.floor(fraction);
    fraction-=rows;
    let n=0;
    for(let row=0;row<rows;row++)for(let j=0;j<columns;j++){
      const z=j-(columns-1)*.5;
      const offset=1+row;
      if(emit(x+u*offset-w*z,y+w*offset+u*z,u*speed,w*speed))n++;
    }
    return n;
  };
}

export function panel(apply){
  const form=document.querySelector('#tuning');
  const key='high-meadow-water-v1';
  let saved={};
  try{saved=JSON.parse(localStorage.getItem(key))||{}}catch{}
  // The previous panel saved even an untouched default on page load.
  if(saved.width===1&&saved.speed===7.5&&saved.drag===1.1&&saved.full===.55)saved={};
  for(const [name,label,min,max,step,unit] of controls){
    const row=document.createElement('label');
    const input=document.createElement('input'),value=document.createElement('output');
    Object.assign(input,{type:'range',name,min,max,step,defaultValue:defaults[name]});
    input.value=Number.isFinite(saved[name])?saved[name]:defaults[name];
    input.oninput=()=>value.textContent=input.value+unit;
    input.oninput();
    row.append(label,value,input);
    form.prepend(row);
  }
  function sync(){
    const settings={};
    for(const [name] of controls){
      const input=form.elements.namedItem(name);
      input.oninput();
      settings[name]=input.valueAsNumber;
    }
    apply(settings);
    try{localStorage.setItem(key,JSON.stringify(settings))}catch{}
  }
  form.oninput=sync;
  form.onreset=e=>{
    e.preventDefault();
    for(const [name] of controls)form.elements.namedItem(name).value=defaults[name];
    sync();
  };
  form.onsubmit=e=>e.preventDefault();
  const open=document.querySelector('#settings');
  const show=on=>{form.hidden=!on;open.setAttribute('aria-expanded',on);if(!on)open.focus()};
  open.onclick=()=>show(form.hidden);
  document.querySelector('#close').onclick=()=>show(false);
  window.addEventListener('keydown',e=>{if(e.key==='Escape')show(false)});
  sync();
}
