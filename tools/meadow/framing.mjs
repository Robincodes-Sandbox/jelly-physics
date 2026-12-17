// Camera stress trajectories in runner units. Hold state keys for one fixed
// tick, group these ticks into paints as the real frame loop does.
export async function record(){
  const {camera}=await import('./camera.js');
  const {defaults}=await import('./feel.js');
  const cases={};
  for(const name of ['run','jumps','step','drop','wall','blast','edge','aim','idle','beacon']){
    const all=[],paints=[];
    for(const hz of [30,60,144]){
      const cam=camera(),rows=[];
      let x=name==='edge'?600:280,y=name==='drop'?344:180,vy=0;
      const painted=[];
      for(let frame=1,t=0;t<300;frame++){
        for(;t<Math.min(300,Math.floor(frame*60/hz));t++){
          const start=t>=20&&t<110;
          let vx=0,aim=0;
          if(['run','edge','wall'].includes(name)&&start)vx=4.275*(name==='wall'&&t>=65?-1:1);
          x=Math.min(754,x+vx/2.25);
          if(name==='step'&&t>=20){
            const n=t-20;
            y=n>=29?228:180+60*n*(40-n)/400;
            vy=n>=29?0:n<21?12.825-.6375*n:-.797*(n-21);
          }else if(name==='jumps'&&t>=20&&t<180){
            const n=(t-20)%40;
            vy=n<21?12.825-.6375*n:-Math.min(12.375,.797*(n-21));
            y=180+60*n*(40-n)/400;
          }else if(name==='drop'&&t>=20&&y>36){
            vy=Math.max(-12.375,vy-.797);
            y=Math.max(36,y+vy/2.25);
          }else vy=0;
          if(name==='aim'&&start)aim=t<55?1:t<90?-1:t%2?1:-1;
          const a=[x,y,vx,vy,0,100,0,0,0,+(name==='step'?t<20||t>=49:name==='jumps'?y===180:vy===0)];
          const opts={settings:defaults,aim:aim?[x+120*aim,y+38]:null,open:name==='run'&&start?1:0,
            blast:name==='blast'&&t===30,points:name==='beacon'?[[x+54,y+26]]:[]};
          cam.follow(a,1000/60,opts);
          const u=cam.left+cam.span/2,v=cam.bottom+cam.rise/2;
          const prev=rows.at(-1);
          rows.push([t,x,y,cam.left,cam.bottom,cam.zoom,cam.span,cam.rise,u,v,prev?u-prev[8]:0,prev?v-prev[9]:0]);
        }
        const row=rows.at(-1);
        if(row)painted.push([row[0],row[8],row[9],row[5]]);
      }
      paints.push({hz,painted});
      all.push(rows);
    }
    const parity=all.every(r=>JSON.stringify(r)===JSON.stringify(all[0]));
    cases[name]={rows:all[0],parity,paints};
  }
  return cases;
}
export function check(cases,assert){
  for(const [name,{rows,parity}] of Object.entries(cases)){
    const peak=i=>Math.max(...rows.map(a=>Math.abs(a[i])));
    const jerk=i=>Math.max(...rows.slice(2).map((a,t)=>Math.abs(a[i]-2*rows[t+1][i]+rows[t][i])));
    const span=i=>Math.max(...rows.map(a=>a[i]))-Math.min(...rows.map(a=>a[i]));
    console.log(name,...[peak(10),peak(11),jerk(10),jerk(11),span(8),span(9),span(5)].map(n=>n.toFixed(3)));
    assert(parity);
    assert(jerk(10)<.75&&jerk(11)<.75,name+' jerk');
    assert(peak(10)<5&&peak(11)<8);
    for(const a of rows){
      assert(a[3]>=0&&a[4]>=0&&a[3]+a[6]<=768.001&&a[4]+a[7]<=432.001);
      assert(a[1]-a[3]>=10&&a[3]+a[6]-a[1]>=10&&a[2]>=a[4]&&a[4]+a[7]>=a[2]+36,name+' safe frame');
    }
    for(const {hz,painted} of cases[name].paints){
      assert(painted.length>=hz*5-2);
      for(let i=1;i<painted.length;i++){
        const [t,x,y,z]=painted[i],prev=painted[i-1];
        assert.equal(x,rows[t][8]);assert.equal(y,rows[t][9]);
        assert(Math.abs(x-prev[1])<5*Math.ceil(60/hz)&&Math.abs(y-prev[2])<8*Math.ceil(60/hz));
        assert(Math.abs(z-prev[3])<.025*Math.ceil(60/hz));
      }
    }
    if(name==='idle'||name==='jumps')assert(span(8)===0&&span(9)===0&&span(5)===0);
    if(name==='step')assert(span(9)===48&&rows.slice(0,49).every(a=>a[9]===214));
    if(name==='drop')assert(rows.findIndex(a=>a[2]<=36)-rows.findIndex(a=>a[4]<=36)>=12);
    if(name==='wall'||name==='aim'){
      const t=name==='wall'?65:55;
      assert(rows.slice(t,t+13).some(a=>a[8]<a[1]));
    }
    if(name==='beacon')assert(rows[0][8]>285&&rows[0][8]<=288);
    if(name==='run'){
      assert(span(5)>.2);
      assert(Math.max(...rows.slice(110).map(a=>a[8]-a[1]))<18);
    }
    if(name==='blast')assert(span(5)>.05&&span(8)===0);
    assert(rows.at(-1)[5]===1&&rows.slice(-15).every(a=>!a[10]&&!a[11]),name+' idle');
  }
}
