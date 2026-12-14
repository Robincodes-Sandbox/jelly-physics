// Compare the observed motion in world coordinates. Every vertex is one physics step.
import {readFileSync,writeFileSync} from 'node:fs';
const phase=process.argv[2]||'C0';
const {traces}=JSON.parse(readFileSync('docs/controls/data/'+phase+'-ticks.json'));
const colours=['#ffc35f','#67ebce','#ed8bbb','#72bbff'];
const parts=['<svg xmlns="http://www.w3.org/2000/svg" width="860" height="474" viewBox="0 0 860 474"><rect width="860" height="474" fill="#10161e"/><g fill="#edf1fa" font-family="monospace" font-size="14">'];
const text=(x,y,s,c='#edf1fa')=>parts.push(`<text x="${x}" y="${y}" fill="${c}">${s}</text>`);
text(32,30,phase+'   WORKSHOP     /     60 Hz     /     one sample per tick');
function panel(left,top,label,keys,field,min,max,start){
  parts.push(`<g transform="translate(${left} ${top})">`);
  text(0,0,label);
  const y=n=>30+104*(max-n)/(max-min);
  for(const n of [min,(min+max)/2,max]){
    text(0,y(n)+4,n,'#99acbf');
    parts.push(`<path d="M40 ${y(n)} h330" stroke="#32404f"/>`);
  }
  for(const n of [0,10,20,30,40,50])text(34+6.6*n,151,start+n,'#99acbf');
  keys.forEach((key,i)=>{
    const points=traces[key].slice(start,start+51).map((r,j)=>[40+6.6*j,y(r[field]).toFixed(2)]).join(' ');
    parts.push(`<polyline points="${points}" fill="none" stroke="${colours[i]}" stroke-width="2" stroke-opacity="0.83"/>`);
    text(40+i*87,174,key,colours[i]);
  });
  parts.push('</g>');
}
panel(32,64,'Jump height (world y, px)',['jump-1','jump-5','jump-12','jump-40'],6,15,55,6);
panel(450,64,'Velocity along floor (m/s)',['turn','stop','air'],7,-1.2,1.2,6);
panel(32,277,'Step off at speed (world y, px)',['edge-1','edge-5','edge-8'],6,70,140,16);
panel(450,277,'Press before landing (world y, px)',['buffer-1','buffer-5','buffer-8'],6,10,100,23);
writeFileSync('docs/controls/shots/'+phase+'-motion.svg',parts.join('\n')+'</g></svg>\n');
