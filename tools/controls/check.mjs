// Gameplay budgets are judged from observed input edges and positions in the real scene.
import {readFileSync} from 'node:fs';
const [tag,phase=tag]=process.argv.slice(2);
const read=k=>JSON.parse(readFileSync('docs/controls/data/'+tag+'-'+k+'.json'));
const physics=tag==='C2before'?'C1':tag;
const metric=k=>JSON.parse(readFileSync('docs/controls/data/'+physics+'-'+k+'.json'));
const t=metric('ticks').traces,m=metric('summary').motion;
if(tag==='C0')Object.assign(t,JSON.parse(readFileSync('docs/controls/data/C0extra-ticks.json')).traces);
function check(label,ok,value){
  console.log(ok?'pass':'FAIL',label,JSON.stringify(value));
  if(!ok)process.exitCode=1;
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
