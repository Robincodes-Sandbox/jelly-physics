// Exercise the same budgets during capture and from the committed time series.
export function checkCamera({start,resized,end,layout,clip,pulse,facing,frames},mode,failures){
  const reduced=mode==='reduced';
  const span=(a,i)=>Math.max(...a.map(r=>r[i]))-Math.min(...a.map(r=>r[i]));
  const gain=frames[0][14]/start.width;
  const error=Math.max(...frames.slice(2).map(r=>Math.hypot(r[16]-780,r[17]-350)));
  const run=frames.filter(r=>r[5]===1);
  const check=(name,ok,value)=>{console.log(mode,ok?'pass':'FAIL',name,value);if(!ok)failures.push(mode+' '+name);};
  const lead=facing.map(r=>+r[4].toFixed(2));
  check('idle facing lead',facing.every((r,i)=>Math.abs(r[2])<.1&&(r[3]>=6)===(i===1)&&(reduced?Math.abs(r[4])<1:(i===1?-1:1)*r[4]>12)),lead);
  const up=frames.filter(r=>r[4]>0&&r[2]-frames[0][2]<15);
  check('quiet through the start of ascent',up.length>=2&&span(up,13)<.25&&span(frames,13)>20,[up.length,span(up,13)]);
  const down=frames.findIndex(r=>r[4]<-2);
  const landing=frames.findIndex((r,i)=>i>down&&r[23]);
  const grounded=frames.slice(landing);
  const reversals=grounded.slice(1).filter((r,i)=>r[13]-grounded[i][13]>.1).length;
  check('no landing bounce or idle drift',down>0&&landing>down&&grounded.length>=24&&reversals===0&&span(grounded.slice(-12),13)<.1,[landing,reversals,span(grounded.slice(-12),13)]);
  const shake=span(pulse,1);
  check('damage actually occurred',pulse.some(r=>r[2].some((n,i)=>i%8===7&&n>0)),pulse.length);
  check('bounded contact motion and reduced setting',reduced?shake<.1:shake>=2&&shake<=4.1,shake);
  check('close view',gain>1.15&&gain<2,gain);
  check('follows horizontal travel',span(run,1)>30&&span(run,12)>50,span(run,12));
  check('follows vertical travel',span(frames,2)>20&&span(frames,13)>20,span(frames,13));
  check('quiet at rest',span(frames.slice(0,7),12)<1&&span(frames.slice(-6),12)<2,span(frames.slice(-6),12));
  check('pointer stays over the same client pixel',error<5,error);
  check('layers locked',frames.every(r=>r[18]<.1),Math.max(...frames.map(r=>r[18])));
  check('safe controls',frames.every(r=>r[19]>0&&r[20]<35&&r[21]<r[22]),frames.length);
  check('restore overview on exit',Math.abs(resized.width/clip-gain)<.01&&resized.width>clip&&Math.abs(end.width-layout)<1,end.width);
  check('no exposed margin',frames.every(r=>r[12]<=r[24]+.1&&r[13]<=start.y+.1&&r[12]+r[14]>=r[24]+start.width-.1&&r[13]+r[15]>=start.y+start.height-.1),frames.length);
}
