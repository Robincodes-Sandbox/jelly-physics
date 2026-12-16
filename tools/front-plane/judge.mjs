// The runs keep all raw samples. Only reduce to peaks and onsets here.
import {readFileSync,existsSync,writeFileSync} from 'node:fs';
import {account} from './ledger.mjs';
import {gzipSync} from 'node:zlib';
const read=p=>JSON.parse(readFileSync(p));
const sum=a=>a.reduce((s,x)=>s+x,0);
const mean=a=>sum(a)/a.length;
const median=a=>a.toSorted((a,b)=>a-b)[Math.floor(a.length/2)];
const rgb=(a,b)=>mean(a.map((v,i)=>Math.abs(v-b[i])));
const round=x=>+x.toFixed(4);
const count=f=>sum(Object.values(f.count));
function inventory(f){
  const ids={...f.count};
  for(const [slot,units] of Object.entries(f.held)){
    const id=[0,2,4,40,6,5][slot]??'slot'+slot;
    ids[id]=(ids[id]||0)+units/8388608;
  }
  return JSON.stringify(ids);
}
function transition(c,a,meter=true){
  const original={'lava':32,'snow':2,'ice':2,'molten glass':39}[c.m];
  const first=count(a[0]);
  const detect=f=>{
    if(c.kind==='contact')return f.count[32]||f.debited?.[2]||count(f)<first;
    if(original)return f.count[original];
    if(c.m==='thermite')return f.events.thermite_melted;
    if(['gunpowder','c4','nitroglycerin'].includes(c.m))return f.events.blasts;
    if(c.m==='water'||c.m==='liquid nitrogen')return meter&&f.transfer?f.transfer.boil>0:count(f)<first||sum(Object.values(f.debited))>0;
    if(c.m==='steam')return !count(f)&&(meter&&f.transfer?f.transfer.puff>0&&f.transfer.steam>0:f.sky>0);
    if(c.m==='foam')return a.every(x=>x.count[33]===first&&first>0);
    return false;
  };
  const onset=a.find(f=>detect(f));
  const products=[...new Set(a.flatMap(f=>Object.keys(f.count)))].sort();
  return [onset?.t??null,products.join(',')];
}
function check(run,items){
  const {c,d,frames:a,control:b}=run;
  const {kind,m,shape,op}=c;
  const key=c.key+'-'+d;
  const tests={},stats={};
  function test(name,ok,detail){
    tests[name]??=[];
    if(!ok)tests[name].push(detail);
  }
  const result={key,c,d,tests,stats};
  if(run.error){test('safety',false,run.error);return result}
  const first=a[0],z=a.at(-1),id=items[m].id;
  const max=k=>Math.max(...a.map(x=>x[k]));
  stats.speed=max('speed');stats.frames=a.length;stats.initial=count(first);stats.final=count(z);
  test('safety',stats.speed<40&&[a,b].filter(Boolean).every(series=>series.every((x,i)=>!i||
    (kind==='lake'?x.t>series[i-1].t:x.tick-series[i-1].tick===x.ticks))), 'tick or velocity guard');
  if(b){
    test('safety',a.length===b.length,'unpaired frames');
    const ms=median(a.map(x=>x.ms)),open=median(b.map(x=>x.ms));
    stats.timing=[ms,open,round(ms/open)];
    test('performance',ms<=1.2*open,stats.timing);
  }
  const closed=!['edit','drain','geometry','fuzz','change','contact'].includes(kind);
  for(const [which,frames] of [['object',a],['open',b]]){
    if(!frames)continue;
    if(['change','contact'].includes(kind)&&frames[0].input){
      const {samples}=account(c,d,items,frames);
      const fault=samples.find(s=>s.faults.length);
      stats.ledger??={};
      stats.ledger[which]={end:samples.at(-1),firstFault:fault};
      test('mass',!fault,fault&&[which,fault.t,...fault.faults]);
      continue;
    }
    const bad=frames.find((x,i)=>{
      if(!i)return false;
      const prev=frames[i-1];
      if(kind==='lake'&&c.side&&x.t===100)return count(x)-count(prev)!==40*24*d*d;
      if(op==='sleep'&&x.t===650)return count(x)-count(prev)!==48*d*d;
      if(kind==='drain'&&[1,3,6].includes(x.t))return false;
      if(kind==='geometry'&&x.t===3&&c.change!=='still')return false;
      if(kind==='edit'&&((op==='dig'&&x.t===3)||(['insert','undo'].includes(op)&&[2,3,5].includes(x.t))))return false;
      if(kind==='fuzz'&&x.t%2&&c.edits[(x.t-1)/2]!=='p')return false;
      if(JSON.stringify([x.bodies,x.ground])!==JSON.stringify([prev.bodies,prev.ground]))return true;
      // The air texture records concentration, not a per-ID mass.
      if(['change','contact'].includes(kind))return m==='steam'||count(x)!==count(prev)||Object.keys(x.debited??{}).length>0;
      return inventory(x)!==inventory(prev);
    });
    test('mass',!bad,bad&&[which,bad.t,inventory(frames[0]),inventory(bad),closed?'closed':'edit or unmetered transfer']);
  }
  if(kind==='lake'){
    test('safety',a.at(-1).t===c.length&&a.every((f,i)=>f.t===i*5),'incomplete lake samples');
    const pure=c.layers.length===1&&!c.side;
    const tail=a.filter(x=>x.t>=z.t-100);
    stats.bottom=z.cube?.bottom;stats.immersion=z.cube?.immersion;stats.rho=round(run.rho);
    stats.energy=[first.energy,tail[0].energy,z.energy];
    stats.energyRange=round(Math.max(...tail.map(f=>f.energy))-Math.min(...tail.map(f=>f.energy)));
    stats.floorGap=z.cube?round(z.cube.bottom-4):undefined;
    stats.peakStrain=Math.max(...a.map(f=>f.cube?.strain??0));
    stats.endK=round(z.K+(z.cube?.K??0));
    stats.lateSpeed=round(Math.max(...tail.map(f=>f.speed)));
    stats.peakTilt=round(Math.max(...tail.map(f=>Math.abs(f.tilt))));
    stats.levelRms=round(Math.sqrt(mean(tail.map(f=>f.tilt*f.tilt))));
    stats.gain=round((z.energy-tail[0].energy)/first.energy);
    stats.lateK=round(mean(tail.map(f=>f.K+(f.cube?.K??0))));
    stats.peakK=round(Math.max(...a.map(f=>f.K+(f.cube?.peak??0))));
    stats.tilt=z.tilt;
    stats.flux=round(sum(a.filter(x=>x.t>=100&&x.t<200).map(x=>x.vx))*5/60);
    test('lake',a.every(f=>!f.bursts&&Number.isFinite(f.energy)&&(shape==='none'||f.cube?.area>0)), 'burst or invalid state');
    if(pure&&shape!=='none'){
      if(run.rho>=1200)test('lake',a.find(f=>f.t===300)?.cube?.immersion>=1,['dense',stats.immersion]);
      if(m==='oil')test('lake',a.find(f=>f.t===300)?.cube?.immersion<1,['oil',stats.immersion]);
    }
    if(c.side)test('lake',stats.flux*c.side>0,['current reversed or blocked',stats.flux,c.side]);
    if(z.t>300&&!c.side){
      const since=a.filter(f=>f.t>=300);
      const crest=since.reduce((best,f)=>f.energy>best.energy?f:best);
      const rise=(crest.energy-since[0].energy)/first.energy;
      stats.recovery=round((z.energy-since[0].energy)/first.energy);
      stats.peakRecovery=round(rise);
      test('lake',rise<=.01,['recovery after 5 s',stats.peakRecovery,crest.t]);
    }
    test('lake',stats.gain<=.01,['late mechanical gain',stats.gain]);
    return result;
  }
  const peak=k=>stats[k]=max(k);
  for(const k of ['wet','front','holes','exposed','above','seam','missing','supported','crest'])peak(k);
  if(kind==='single'||kind==='fixed'){
    const expected=items[m].family==='solid'?(first.ground[id]||0)-(id===1?1472*d*d:id===51?1728*d*d:0):first.count[id];
    test('identity',expected>0&&first.area>0&&(!b||!max('dryCovered')),[expected,first.area,max('dryCovered')]);
  }
  if(['bank','geometry','layer'].includes(kind)){
    if(shape==='chamber')test('thickness',a.every(f=>f.chamber?.length===8),'chamber removed');
    if(shape==='ceiling')test('thickness',max('roofPaint')===0,['painted full-depth ceiling',max('roofPaint')]);
    const stop=['legacy','wall'].includes(shape);
    const bad=a.find(f=>stop?f.dryCovered:f.holes||f.exposed||(f.top>12&&!['edge','wide'].includes(shape)&&f.flanks<2));
    test('thickness',!bad,bad&&[bad.t,bad.holes,bad.exposed,bad.dryCovered,bad.flanks]);
    if(!stop)test('surface',!stats.above&&stats.seam<=2&&!stats.holes,[stats.above,stats.seam,stats.holes]);
  }
  if(kind==='bank'||kind==='layer'){
    let worst=0,wrong=0;
    for(const f of a)for(let i=0;i<(kind==='layer'?2:1);i++){
      const [centre,bank]=f.bands[i],other=f.bands[1-i][1];
      if(!f.core||kind==='layer')worst=Math.max(worst,rgb(centre,bank));
      if(kind==='layer'&&rgb(other,bank)>0&&rgb(centre,bank)>=rgb(centre,other))wrong++;
    }
    stats.rgb=round(worst);
    test('colour',worst<=32&&!wrong&&a.every(f=>f.wet>0),[stats.rgb,wrong]);
    if(kind==='layer')test('layer',!!first.count[id]&&!!first.count[items[c.upper].id]&&!wrong&&!stats.holes,[wrong,stats.holes]);
  }
  if(kind==='flow'||kind==='through'){
    const gain=x=>Math.max(...x.map(f=>f.past))-x[0].past;
    stats.gain=gain(a);stats.open=gain(b);
    stats.exit=a.find(f=>f.past>first.past)?.t??null;
    stats.residence=round(sum(a.map(x=>x.inside))/count(first));
    // The dry wall can change colour on its own. Keep the original
    // gate and require independent raster evidence at the pulse too.
    stats.frontTicks=a.filter(x=>x.front).length;
    if(first.bandsAtGate){
      const gate=(frames,i)=>frames.map(f=>f.bandsAtGate[i]);
      const inside=gate(a,1),past=gate(a,2);
      const outside=past.reduce((p,x)=>p+x.n-x.visible,0);
      stats.transport={
        seenTicks:inside.filter(x=>x.visible>0).length,
        over:Math.max(...inside.map(x=>x.over)),
        projected:sum(past.map(x=>x.n)),belowAlpha:outside,
        visibleExit:Math.max(...past.map(x=>x.visible)),
        finalBands:z.bandsAtGate.map(x=>x.n),
        finalForward:round(sum(z.bandsAtGate.map(x=>x.forward))/stats.initial),
        finalBackward:round(sum(z.bandsAtGate.map(x=>x.back))/stats.initial)
      };
      test('flux',a.every(x=>x.bandsAtGate[1].n===x.inside&&x.bandsAtGate[2].n===x.past),
        'particle band count disagrees with transport');
      if(c.m==='sand'&&shape==='chamber')test('flux',inside.every(x=>x.visible===x.n),
        ['sand under skin',sum(inside.map(x=>x.n-x.visible))]);
      if(stats.gain>0)test('flux',stats.transport.visibleExit>0&&stats.transport.seenTicks>0,'invisible transit');
    }
    stats.remaining=[z.inside,b.at(-1).inside,count(first)];
    test('flux',!stats.open||(stats.gain>=.25*stats.open&&stats.frontTicks>0),[stats.gain,stats.open,stats.frontTicks]);
    test('motion',!stats.missing,['missing under flanks',stats.missing,stats.supported]);
    test('residence',!stats.open||(stats.exit!==null&&z.inside<=b.at(-1).inside+.5*count(first)),[stats.exit,...stats.remaining]);
  }
  if(kind==='drain')test('drain',!z.ghost&&!count(z)&&a[3].wet>0,[z.ghost,count(z),a[3].wet]);
  if(kind==='change'||kind==='contact'){
    const [t,p]=transition(c,a),[u,q]=transition(c,b);
    stats.phase=[t,u,p,q];
    stats.snapshotPhase=[transition(c,a,false)[0],transition(c,b,false)[0],p,q];
    test('phase',t!==null&&u!==null&&Math.abs(t-u)<=5&&p===q,stats.phase);
    if(kind==='contact')test('layer',first.count[2]&&first.count[id],[first.count]);
  }
  if(kind==='move'||kind==='pour'){
    const pose=f=>f.player??f.blob??f.poses[0];
    if(kind==='pour')test('motion',stats.speed>0&&a.some(f=>f.inside!==first.inside||f.past!==first.past||f.area!==first.area),'stationary pour');
    else if(op==='sleep'){
      stats.sleep=[a[649].sleep[2],Math.max(...a.slice(651).map(f=>f.sleep[0]))];
      test('motion',stats.sleep.every(x=>x>0),stats.sleep);
    }else{
      const x=pose(first),end=pose(z);
      const travel=i=>Math.max(...a.map(f=>Math.abs(pose(f)?.[i]-x?.[i])));
      const dx=travel(0),dy=travel(1);
      stats.travel=[round(dx),round(dy)];
      const success={stand:Math.max(dx,dy)<=2,crouch:a.some(f=>f.player?.[4]===5),exit:end?.[1]>x?.[1]+4,
        walk:dx>=1,run:dx>=1,jump:dy>=1,land:x?.[1]-end?.[1]>=1,drag:dx>=1,eject:dy>=1,fall:dy>=1};
      test('motion',success[op]??Math.max(dx,dy)>=1,[op,...stats.travel]);
    }
    test('motion',!stats.missing,['missing under flanks',stats.missing,stats.supported]);
  }
  if(kind==='edit'||kind==='fuzz'){
    const rule=kind==='edit'?'state':'fuzz';
    test(rule,!tests.mass.length&&a.every(f=>f.area>0)&&!tests.safety.length,['inventory, area or clock']);
    if(op==='pause')test('state',a.slice(2,6).every(f=>!f.ticks&&!f.mismatch),'pause changed');
    if(op==='speed')test('state',a.every(f=>f.ticks===(f.t+1)%2),'half time');
    if(['insert','undo','reload'].includes(op)){
      const index=op==='reload'?4:5;
      test('state',inventory(a[index])===inventory(a[op==='reload'?3:1]),'inventory on restore');
      if(op!=='reload')test('state',z.mismatch<=a[1].area*.01,[z.mismatch,a[1].area]);
    }
    if(op==='mirror')test('mirror',z.mirrored<=.05*z.area,[z.mirrored,z.area]);
  }
  if(kind==='reset')test('state',!max('sky'),['sky',max('sky')]);
  return result;
}

export function judge(dir,plan,selected=plan.cases,densities=[1,2],routes=false,archive=false,focus=null){
  const result=[],raw=[[],[]],hashes=new Set(),missing=[];
  for(const c of selected){
    const pair=[];
    for(const d of densities){
      if(focus&&!focus.has(c.key+'-'+d))continue;
      const path=dir+'/'+c.key+'-'+d+'.json';
      if(!existsSync(path)){missing.push(path);continue}
      const run=read(path);
      if(run.c.key!==c.key||run.d!==d)throw Error('wrong case '+path);
      hashes.add(run.sha);
      const row=check(run,plan.items);
      if(archive)raw[d-1].push(run);
      pair.push(row);result.push(row);
    }
    if(pair.length===2){
      const [l,h]=pair.map(r=>r.stats);
      const held=['bank','geometry','layer'].includes(c.kind);
      const same=(!!l.initial===!!h.initial)&&(!held||(Math.abs(l.crest-h.crest)<=2&&!!l.holes===!!h.holes));
      for(const r of pair)r.tests.density=same?[]:[[l.crest,h.crest,l.holes,h.holes]];
    }
  }
  if(focus&&result.length!==focus.size)throw Error('incomplete timing replay');
  const byKey=new Map(result.map(r=>[r.key,r]));
  for(const r of result)if(['flow','through'].includes(r.c.kind)&&r.c.side===1){
    const twin=byKey.get(r.c.key.slice(0,-1)+'-1-'+r.d);
    if(twin){
      const gap=Math.abs(twin.stats.gain-r.stats.gain);
      twin.tests.mirror=r.tests.mirror=gap<=.25*r.stats.initial?[]:[[gap,r.stats.initial]];
    }
  }
  if(routes)for(const v of read(dir+'/routes.json'))result.push({key:v.mode+'-'+v.quality,c:{kind:'viewer'},tests:{variants:v.errors},stats:v});
  if(archive)for(const d of densities)writeFileSync(dir+'/ticks-'+d+'.json.gz',gzipSync(JSON.stringify(raw[d-1])));
  const failures=result.filter(r=>Object.values(r.tests).some(x=>x.length));
  const groups={};
  for(const [rule]of plan.rules){
    const rows=result.filter(r=>rule in r.tests),bad=rows.filter(r=>r.tests[rule].length);
    groups[rule]=[bad.length,rows.length];
  }
  const summary={hashes:[...hashes],runs:result.length,failed:failures.length,missing,groups,result};
  writeFileSync(dir+'/verdicts.json',JSON.stringify(summary)+'\n');
  console.log(JSON.stringify({...summary,result:undefined,missing:missing.length},null,0));
  return failures.length||missing.length||hashes.size!==1;
}
if(process.argv[1]?.endsWith('/judge.mjs')){
  const dir=process.argv[2];
  if(judge(dir,read(dir+'/plan.json'),undefined,undefined,existsSync(dir+'/routes.json'),!!process.env.ARCHIVE))process.exitCode=1;
}
