// Use the browser's event identities to locate each phase in runner_input.
// Discard the event tick itself because it can already have been sampled.
import assert from 'node:assert/strict';

export function checkRelease({frames,events,camera},mode,firstDown,firstUp){
  const single=frames.some((r,i)=>i&&frames[i-1][5]&&frames[i-1][10]&&!!r[5]!==!!r[10]);
  assert.ok(single,'no independently held action after the overlap');
  assert.ok(events?.every(r=>r[4]&&r[1]!=='pointercancel'),'expected trusted, uncancelled touches');
  const down=events.filter(r=>r[1]==='pointerdown');
  const up=events.filter(r=>r[1]==='pointerup');
  const lost=events.filter(r=>r[1]==='lostpointercapture');
  const order=first=>first==='move'?['move','hose']:['hose','move'];
  assert.deepEqual(down.map(r=>r[3]),order(firstDown));
  assert.deepEqual(up.map(r=>r[3]),order(firstUp));
  assert.notEqual(down[0][2],down[1][2]);
  assert.deepEqual(lost.map(r=>r.slice(2,4)),up.map(r=>r.slice(2,4)));
  for(const r of up)assert.equal(r[2],down.find(d=>d[3]===r[3])[2]);
  assert.ok(frames.every((r,i)=>!i||r[0]>frames[i-1][0]),'distinct input ticks');
  assert.ok(Math.abs(camera[0]-(mode==='follow'?1.5:1))<.01);
  assert.ok(camera[1]>=camera[3]&&camera[2]<=camera[4]&&camera[2]-camera[1]>=720);
  function interval(from,to,min,move,hose){
    const rows=frames.filter(r=>r[0]>from&&r[0]<to);
    assert.ok(rows.length>=min,'short interval after tick '+from);
    for(const r of rows){
      assert.deepEqual([r[5],r[10],r[11]],[Number(move),hose,5],'input at tick '+r[0]);
    }
    return rows;
  }
  interval(down[0][0],down[1][0],3,firstDown==='move',firstDown==='hose');
  const both=interval(down[1][0],up[0][0],18,true,true);
  const keep=interval(up[0][0],up[1][0],10,firstUp==='hose',firstUp==='move');
  const idle=interval(up[1][0],Infinity,4,false,false);
  const delta=(rows,k)=>rows.at(-1)[k]-rows[0][k];
  assert.ok(delta(both,1)>5&&delta(both,9)>25&&delta(both,12)>0,'run, aim and emit');
  const dx=delta(keep,1),dy=delta(keep,9),gain=delta(keep,12);
  if(firstUp==='move'){
    assert.ok(Math.abs(delta(keep.slice(2),1))<1,'runner should brake');
    assert.ok(dy < -20&&gain>0,'hose should track drag and keep emitting');
  }else{
    assert.ok(dx>4,'run should continue');
    assert.ok(gain<=0,'particle count kept growing after hose release');
  }
  return {mode,firstDown,firstUp,both:both.length,single:keep.length,idle:idle.length,dx:+dx.toFixed(2),aimDelta:dy,particleDelta:gain};
}
