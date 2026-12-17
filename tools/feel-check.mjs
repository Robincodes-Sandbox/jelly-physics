// Local only. No preview installation, saved preferences or running viewer required.
import {createServer} from 'node:http';
import {spawn} from 'node:child_process';
import {readFile} from 'node:fs/promises';
import {fileURLToPath} from 'node:url';
import {extname,resolve,sep} from 'node:path';
import {once} from 'node:events';

const cwd=fileURLToPath(new URL('../',import.meta.url)),root=resolve(cwd,'public');
const mime={'.js':'text/javascript','.wasm':'application/wasm','.css':'text/css','.html':'text/html','.png':'image/png'};
const server=createServer(async(req,res)=>{
  try{
    let path=new URL(req.url,'http://localhost').pathname;
    if(path==='/favicon.ico'){res.writeHead(204);res.end();return}
    if(path.endsWith('/'))path+='index.html';
    const file=resolve(root,'.'+path);
    if(!file.startsWith(root+sep))throw Error();
    const bytes=await readFile(file);
    res.writeHead(200,{'Content-Type':mime[extname(file)]||'application/octet-stream'});
    res.end(bytes);
  }catch{res.writeHead(404);res.end()}
});
server.listen(0,'127.0.0.1');
await once(server,'listening');
try{
  const url='http://127.0.0.1:'+server.address().port+'/game/';
  const cases=process.argv.slice(2);
  for(const name of cases.length?cases:['feel','action','fire','abuse','climb']){
    const child=spawn(process.execPath,['tools/meadow-run.mjs',name,url,'target/feel-check'],{cwd,stdio:'inherit'});
    const [code]=await once(child,'exit');
    if(code!==0)throw Error('Failed '+name);
  }
}finally{server.close()}
