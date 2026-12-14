// Gameplay budgets are judged from observed input edges and positions in the real scene.
import {readFileSync} from 'node:fs';
const [tag,phase=tag]=process.argv.slice(2);
const read=k=>JSON.parse(readFileSync('docs/controls/data/'+tag+'-'+k+'.json'));
const t=read('ticks').traces,m=read('summary').motion;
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
