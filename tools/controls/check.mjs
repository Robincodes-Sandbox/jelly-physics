import {checkCamera} from './camera-check.mjs';
// Gameplay budgets are judged from observed input edges and positions in the real scene.
import {readFileSync,existsSync} from 'node:fs';
const [tag,phase=tag]=process.argv.slice(2);
const read=k=>JSON.parse(readFileSync('docs/controls/data/'+tag+'-'+k+'.json'));
if(phase==='RELEASE'){
  const {checkRelease}=await import('./release-check.mjs');
  const runs=[];
  if(existsSync('docs/controls/data/'+tag+'-touch.json')){
    // Historical recordings have one movement-first trial with a joint lift.
    checkRelease(read('touch'),'follow','move','move');
    throw Error('missing other release orders');
  }
  for(const mode of ['full','follow'])for(const down of ['move','hose'])for(const up of ['move','hose']){
    runs.push(checkRelease(read([mode,down,up,'touch'].join('-')),mode,down,up));
  }
  console.log(JSON.stringify(runs,null,2));
  process.exit(0);
}
if(phase==='C3'||tag==='C3before'){
  const failures=[];
  for(const mode of ['follow','reduced'])checkCamera(read(mode),mode,failures);
  if(tag!=='C3before'){
    const hud=read('layout'), touch=read('touch');
    for(const device of ['phone','desktop']){
      for(const key of ['start','hose']){
        const q=hud[device][key];
        check(device+' '+key+' HUD',q.covered<8&&(device==='phone'?q.hazardClear:q.droneClear),q.covered);
      }
    }
    check('simultaneous touch during follow',touch.camera[0]>1.4&&touch.frames.filter(r=>r[5]&&r[10]).length>=18,touch.camera);
  }
  process.exit(failures.length||process.exitCode?1:0);
}
if(phase==='REVIEW'){
  review();
  process.exit(process.exitCode||0);
}
const physics=tag==='C2before'?'C1':tag;
const metric=k=>JSON.parse(readFileSync('docs/controls/data/'+physics+'-'+k+'.json'));
const t=metric('ticks').traces,m=metric('summary').motion;
if(tag==='C0')Object.assign(t,JSON.parse(readFileSync('docs/controls/data/C0extra-ticks.json')).traces);
function check(label,ok,value){
  console.log(ok?'pass':'FAIL',label,JSON.stringify(value));
  if(!ok)process.exitCode=1;
}
if(phase==='FIX'||phase==='COMBAT'){
  if(phase==='FIX'&&!/^S[12]$|^C3$/.test(tag))review();
  shipped();
  process.exit(process.exitCode||0);
}
const [tap,brief,long,held]=m.jumps.map(r=>r[1]);
check('independent heights and room to clear low steps',tap>15&&tap+1<brief&&brief+1<long&&long<held&&held-tap>8&&held>29&&held<35,[tap,brief,long,held]);
check('held apex extends time near top',m.jumps[3][2]>=8,m.jumps[3]);
check('first step and stop within two ticks',m.top<=2&&m.stop<=2,[m.top,m.stop]);
check('ground reverse',m.reverse<=2&&m.fullReverse<=4,[m.reverse,m.fullReverse]);
check('air reversal after sustained input',m.airReverse<=10&&m.airGain<0.25,m.airReverse);
for(const key of ['edge','buffer']){
  const a=m[key];
  check(key+' early and late boundaries',a.join(',')==='1,2,3,4,5',a);
  for(const n of a){
    const rows=t[key+'-'+n];
    const rising=rows.filter((r,i)=>i&&r[8]>1&&rows[i-1][8]<=0);
    check(key+' '+n+' single response',rising.length===1&&rising[0][0]>=rows.find(r=>r[2])[0],rising.map(r=>r[0]));
  }
}
const correction=Math.max(...t.corner.map(r=>Math.abs(r[5]-64)));
check('head clears side of lip',m.corner>=held-1&&correction>0&&correction<=3,[m.corner,correction]);
check('solid roof blocks jump',!!t.roof&&Math.max(...t.roof.map(r=>r[6]))<42&&t.roof.every(r=>r[5]===64),t.roof?.at(-1)?.[6]);
check('no second jump',!!t.double&&Math.max(...t.double.map(r=>r[6]))<55,t.double?.at(-1)?.[6]);
check('terrain',t.chip.at(-1)[5]>150&&t.slope.at(-1)[5]>150&&t['step-8'].at(-1)[5]<100,t.slope.at(-1)[5]);
check('swim, drag and walking in sand',Math.max(...t.water.map(r=>r[6]))>80&&Math.max(...t.jelly.map(r=>r[6]))<45&&t.sand.at(-1)[5]>68,t.sand.at(-1)[5]);
check('fall cap and landing',Math.min(...t.drop.map(r=>r[8]))>=-5.41&&t.drop.at(-1)[9]===1,t.drop.at(-1)[6]);
if(+phase.slice(1)>=2){
  for(const mode of ['desktop','phone']){
    const d=read(mode),a=d.frames,first=a[0],input=first[19];
    check(mode+' setup aim',mode!=='phone'||(input[3]>first[2]&&Math.abs(input[4]-first[3])<35),input.slice(3,5));
    check(mode+' control hints',mode==='phone'?/drag/i.test(d.hints)&&!/Esc/.test(d.hints):/space/i.test(d.hints)&&/aim/i.test(d.hints),d.hints);
    const pixels=d.pixels||{};
    check(mode+' trigger cue',pixels.jet?.on>0&&pixels.released?.on===0,pixels.jet);
    const flash=a.filter(r=>r[18].some((x,i)=>i%8===7&&x>0));
    check(mode+' contact cue with actual damage',flash.length&&pixels.contact?.hit>0&&!pixels.start?.hit&&!pixels.jet?.hit&&
      flash.some(r=>r[18].some((x,i)=>i%8===6&&x<100)),pixels.contact);
    const after=a.filter(r=>r[0]>d.times.end);
    check(mode+' input ends',after.length&&!after.at(-1)[19][5],after.at(-1)?.[19]);
  }
}
if(+phase.slice(1)>=2){
  const a=read('touch').frames,both=a.filter(r=>r[5]>0&&r[10]);
  check('touch movement, drag and flow together',both.length>=18&&both.at(-1)[9]-both[0][9]>25&&both.at(-1)[12]>both[0][12],both.length);
  check('touch motion and action released',!a.at(-1)[5]&&!a.at(-1)[10],a.at(-1)[0]);
}

// FIX-C1. Every numbered result comes from browser input, state or pixels.
function shipped(){
  const {scale}=read('ticks'),x=read('extra').traces,f=read('fight'),hud=read('layout');
  if(scale!==.0375||read('extra').scale!==scale)throw Error('Workshop requires 37.5 mm fixtures');
  const max=(a,i)=>Math.max(...a.map(r=>r[i])),min=(a,i)=>Math.min(...a.map(r=>r[i]));
  const hp=a=>a.filter((r,i)=>i&&r[10]<a[i-1][10]).map(r=>r[0]);
  const damage=[0,1].map(i=>100-min(t['spray-'+i].filter(r=>r[15]>=0),15));
  check('01 spray affects both robots',damage.every(n=>n>5),damage);
  const hits=hp(x.duo),blink=f.rows.filter(r=>r[14][1]>0).length;
  check('02 repeated contact protected and visible',hits.length>0&&hits.every((n,i)=>!i||n-hits[i-1]>=29)&&blink>0,{hits,blink});
  const intro=hud.phone.tutorial;
  check('03 safe tutorial',intro.length>30&&min(intro,6)===100&&max(intro,0)-min(intro,0)<=1,[intro.length,min(intro,6),max(intro,0)-min(intro,0)]);
  if(phase==='FIX')for(const [name,states] of Object.entries(hud)){
    for(const key of ['help','choices']){
      const rows=states[key]?.pauseFrames??[];
      check('03 '+name+' '+key+' freezes time and health',rows.length>=30&&rows.every(r=>r[1]>0&&r.every((n,i)=>n===rows[0][i])),rows.length);
    }
  }
  const fight=f.rows.filter(r=>r[1]<f.rows[0][1]+32);
  const target=r=>r[7].findIndex((v,i)=>i%8===0&&v===f.target);
  const hit=fight.find(r=>target(r)>=0&&r[7][target(r)+6]<100);
  const shake=Math.max(...fight.map(r=>Math.abs(r[8]-fight[0][8])));
  const stopped=new Map();
  for(const r of fight)stopped.set(r[1],r[0]-(fight.find(b=>b[1]===r[1])[0]));
  const hold=stopped.get(hit?.[1])??0,death=fight.some(r=>target(r)<0&&r[14][0]>0);
  const sound=f.sounds.filter(r=>r[1]==='running').length;
  check('04 damage, short stop, bounded motion, audible hit and defeat',hit&&hold>=32&&hold<86&&shake>=1.9&&shake<=4.1&&sound&&death,{hold,shake,sound,death});
  if(phase==='FIX')movement();
  else console.log('pending 05–16, run FIX for full results');
  function movement(){
    const speed=max(t.stop,7)/scale;
    check('05 walking px per second',speed>=108&&speed<=140,speed);
    check('stop, acceleration, full reversal and forgiveness',m.top<=3&&m.stop<=2&&m.fullReverse<=4&&['edge','buffer'].every(k=>m[k].join(',')==='1,2,3,4,5'),[m.top,m.stop,m.fullReverse,m.edge,m.buffer]);
    const [tap,,,full]=m.jumps;
    check('06 airtime at 60 Hz',full[3]>=36&&full[3]<=42,full);
    const reach=t['gel-1'].some(r=>r[9]&&r[23]>0&&Math.abs(r[6]-r[23])<4&&Math.abs(r[5]-r[21])<21);
    if(existsSync('docs/controls/data/'+tag+'-routes.json')){
      const {routes}=read('routes');
      for(const [device,left,right,deck,bots] of [['desktop',105,258,77,4],hud.phone.start.sprite?.source===308?['phone',46,118,138,3]:['phone',43,109,148,3]]){
        for(const dir of ['left','right']){
          const a=routes[device+'-'+dir];
          const land=a.find(r=>r[6]&&r[9]>0&&Math.abs(r[5]-deck)<2&&(dir==='left'?r[4]<left-10:r[4]>right+10));
          check('07 '+device+' bridge to '+dir+' bank',a[0][12]===bots&&!!land&&min(a,5)>deck-4,land?.slice(0,7));
        }
      }
      const loop=routes['desktop-return']||[];
      const far=loop.find(r=>r[4]>359&&r[6]&&Math.abs(r[5]-77)<2);
      const back=loop.find(r=>r[0]>far?.[0]&&r[4]<245&&r[6]&&Math.abs(r[5]-77)<2);
      check('07 far shelf and back to bridge',far&&back&&loop.filter(r=>r[2]).length===2,[far?.[0],back?.[0]]);
      for(const key of ['tap','full']){
        const a=routes['desktop-'+key];
        const stood=a.filter(r=>r[6]&&r[9]>0&&r[11]>0&&Math.abs(r[4]-r[10])<18&&Math.abs(r[5]-r[11])<4);
        const held=a.filter(r=>r[3]).length;
        const step=max(a.slice(1).map((r,i)=>[Math.abs(r[5]-a[i][5])]),0);
        check('07 '+key+' stands on live cube',held===(key==='tap'?1:40)&&stood.length>=12&&step<=6.1,{held,standing:stood.length,step});
      }
    }else check('07 Workshop routes recorded',false,tag);
    const fraction=tap[1]/full[1];
    check('07 controlled tap and gelatin foothold',fraction>=.4&&fraction<=.5&&reach&&min(t['gel-1'],10)===100,{fraction,reach,hp:min(t['gel-1'],10)});
    const fall=-min(t.drop,8)/scale;
    check('08 terminal fall px per second',fall>=350,fall);
    check('09 air reversal within eight ticks',m.airReverse<=8&&t.airturn[35][7]>0,m.airReverse);
    const fails=Object.entries(x).filter(([k,a])=>/^(toe|stride)/.test(k)&&max(a,5)<110).map(([k])=>k);
    check('10 all 24 step approaches',Object.keys(x).filter(k=>/^(toe|stride)/.test(k)).length===24&&!fails.length&&max(t['step-8'],5)<103,fails);
    const slope=t.downhill.filter(r=>r[5]>97&&r[5]<135);
    check('11 stays planted downhill',slope.length>=12&&slope.filter(r=>!r[9]).length<=1,[slope.length,slope.filter(r=>!r[9]).length]);
    const lift=max(t.lip,6)-t.lip[9][6],shift=64-min(t.lip,5);
    check('12 clear a four pixel lip and respect a solid roof',lift>=full[1]-1&&shift>0&&shift<=4&&max(t.roof,6)<42,[lift,shift]);
    check('13 exit water onto dry shelf',t.pit.some(r=>r[5]>115&&r[6]>=54&&r[9]),max(t.pit,5));
    check('14 clear both faces of the heap without jumping',crossed(t.heap),[max(t.heap,5),max(t.heap,6)]);
    const drops=[30,59,60,61,79,80,81,120].map(n=>100-min(x['phase-'+n]??t['fall-'+n],10));
    check('15 increasing drop damage',drops.every((v,i)=>!i||v>=drops[i-1])&&drops[6]>drops[2],drops);
    const moving=t.face.filter(r=>r[7]>1&&r[1]&&!r[4]);
    check('16 face movement while idle action points back',moving.length>15&&moving.every(r=>r[20]<6),[moving.length,moving.filter(r=>r[20]>=6).length]);
  }
  const phone=Object.values(hud.phone).filter(s=>s.sizes&&s!==hud.phone.editor).flatMap(s=>Object.values(s.sizes));
  check('17 touch targets at least 44 by 44',phone.length>=10&&phone.every(([w,h])=>w>=44&&h>=44),[min(phone,0),min(phone,1)]);
  check('18 unambiguous pause key',!/^spc|space$/i.test(hud.desktop.editor.pause||'')&&!!hud.desktop.editor.pause,hud.desktop.editor.pause);
  const notes=new Set(f.sounds.filter(r=>r[1]==='running').map(r=>r[2]));
  check('19 distinct action, contact and defeat audio with hit stop and shake',notes.size>=3&&hold>=32&&hold<86&&shake>=1.9&&shake<=4.1,[...notes]);
  check('20 kill bracket and burst after removal',fight.some(r=>target(r)<0&&r[14][0]>0&&r[14][3]>0),death);
  const clear=hud.phone.hose;
  check('21 phone hazard clear',clear.covered<8&&clear.hazardClear&&hud.phone.start.hazardClear,[clear.covered,clear.hazardClear]);
  const size=[hud.phone.start.sprite,clear.sprite];
  check('21 head and feet unobstructed',size.every(s=>s?.frame===0&&s.clear),size.map(s=>s?.height));
  const bar=hud.desktop.hose;
  check('22 single desktop row and clear drone band',bar.wrap==='nowrap'&&bar.font>=14&&bar.droneClear&&bar.covered<8,[bar.wrap,bar.font,bar.droneClear]);
  check('23 no HP lost during phone tour',min(intro,6)===100&&intro.length>=30,min(intro,6));
  const visual=/^S[012]$/.test(tag)?JSON.parse(readFileSync('docs/controls/data/C'+tag[1]+'-desktop.json')):read('desktop');
  check('24 amber marks visible over water',visual.pixels?.jet?.amber>0&&visual.pixels?.sustained?.amber>0,visual.pixels?.jet);
  const proof='docs/receipts/'+tag+'.json';
  const handset=existsSync(proof)?JSON.parse(readFileSync(proof)).handset:null;
  check('25 handset limitation disclosed',/two-finger release order remains unverified on a real handset/i.test(handset),handset);
  for(const [name,d] of Object.entries(hud)){
    check(name+' HUD coverage and slot selection',d.start.covered<8&&d.hose.covered<8&&!d.start.hose&&d.hose.hose&&!d.start.bar&&d.editor.tools&&!!d.start.sizes['slot-pick']&&!!d.help?.help,[d.start.covered,d.hose.covered]);
  }
}

function crossed(a){
  const crest=a.find(r=>r[5]>124&&r[5]<160&&r[6]>32&&r[9]);
  return crest&&a.some(r=>r[0]>crest[0]&&r[5]>207&&r[6]<23&&r[9])&&!a.some(r=>r[2]);
}

// FIX-F3. The paired fixtures do not use a fight or HUD event to infer a landing.
function review(){
  const {scale,traces:a}=read('review');
  if(scale!==.0375)throw Error('expected Workshop scale');
  const peak=rows=>Math.max(...rows.map(r=>r[6]));
  const rise=n=>peak(a['jump-'+n])-a['jump-'+n][9][6];
  const full=rise(40);
  for(const n of [1,3,4,5,6,8]){
    const rows=a['jump-'+n],h=rise(n),fraction=h/full;
    check('07 jump hold in ticks '+n,rows.filter(r=>r[3]).length===n&&
      (n===8?fraction>.5&&fraction<1:fraction>=.4&&fraction<=.5),
      {h,fraction,air:rows.find(r=>r[0]>10&&r[9])?.[0]-10});
  }
  const stand=rows=>rows.filter(r=>r[9]&&r[23]>0&&Math.abs(r[6]-r[23])<4&&Math.abs(r[5]-r[21])<21).length;
  check('07 gelatin tap with mantle and held jump',stand(a['gel-5'])>=3&&stand(a['gel-40'])>=3,[stand(a['gel-5']),stand(a['gel-40'])]);
  if(!/^S[012]$|^F3$/.test(tag)){
    const controlFile=k=>JSON.parse(readFileSync('docs/controls/data/'+tag+'off-'+k+'.json'));
    const off=controlFile('mantle').traces;
    const modes=[read('routes').routes,controlFile('routes').routes];
    for(const [control,n] of [['tap',1],['short',5],['full',40]]){
      const r=modes.map(m=>m['desktop-'+control]);
      const standing=r.map(rows=>rows.filter(s=>s[6]&&s[9]>0&&s[11]>0&&Math.abs(s[4]-s[10])<18&&Math.abs(s[5]-s[11])<4).length);
      const gel=off['gel-'+n],unassisted=peak(gel)-gel[19][6];
      check('07 cube assistance comparison '+n,r.every(rows=>rows.filter(s=>s[3]).length===n)&&standing[0]>=12&&
        (n===40?standing[1]>=12&&stand(gel)>=3:!standing[1]&&!stand(gel))&&Math.abs(unassisted-rise(n))<.5,
        {standing,unassisted,gelTicks:stand(gel)});
    }
  }
  const [fall,sink,dive]=[a['fall-80'],a.sink,a.dive];
  const depth=sink[50][6]-dive[50][6];
  const speeds=[dive,sink].map(rows=>-Math.min(...rows.slice(35).map(r=>r[8]))/scale);
  check('13 downstroke versus passive release',Math.abs(dive[34][6]-sink[34][6])<1&&depth>10&&speeds[1]>0&&speeds[0]>speeds[1]*1.8,{depth,speeds});
  const walk=Math.max(...a.stop.map(r=>r[7]))/scale;
  // Start after three acceleration ticks. End before the boots reach the surface.
  const wade=(a.sand[24][5]-a.sand[12][5])*5;
  const overall=(a.sand.at(-1)[5]-a.sand[9][5])*60/(a.sand.length-10);
  check('14 wading speed before surfacing',wade>=walk*.6&&wade<=walk*.75&&overall>=walk*.6&&
    a.sand.slice(12,25).every(r=>r[1]&&!r[2]&&r[6]<39),{walk,wade,fraction:wade/walk,overall});
  check('14 climb and descend separate heap',!!crossed(a.heap),[peak(a.heap),a.heap.at(-1)[5]]);
  const land=fall.findIndex(r=>r[9]);
  const dust=fall.filter(r=>r[24]>0),sounds=fall.filter(r=>r[25]>0);
  check('15 dust and one sound at the 80 px landing',land>0&&fall[land-1][8]<0&&dust[0]?.[0]===land&&
    dust.at(-1)[0]<land+15&&sounds.length===1&&sounds[0][0]===land,{land,dust:dust.length,hz:sounds.map(r=>r[25])});
  const {start,hose}=read('layout').phone;
  const size=[start,hose].map(s=>[s.width,s.sprite?.height]);
  const top=['slot-pick','runner-material','hose-strength','play-pause','play-help'].map(k=>hose.sizes?.[k]);
  check('21 phone width and single row',size.every(([w,h])=>w>=386&&h>=80)&&
    Math.abs(size[0][1]-size[1][1])<.5&&top.every(b=>b&&Math.abs(b[3]-top[0][3])<1&&b[2]>=0&&b[2]+b[0]<=390),size);
}
