"""Serial #470 replay. Do not run other tests alongside this one."""
from pathlib import Path
from statistics import median
from datetime import datetime
import json, os, re, subprocess, sys, time

# Sample host ticks directly. Running top for each reading occupied a core.
import ctypes
lib=ctypes.CDLL(None)
def ticks():
    stats=(ctypes.c_uint*4)()
    n=ctypes.c_uint(4)
    assert lib.host_statistics(lib.mach_host_self(),3,stats,ctypes.byref(n))==0 and n.value==4
    return list(stats)
def idle():
    a=ticks()
    time.sleep(1)
    delta=[(y-x)%2**32 for x,y in zip(a,ticks())]
    return round(100*delta[2]/sum(delta),2)

url, dst = sys.argv[1:]
folder = Path(dst)
folder.mkdir(parents=True, exist_ok=True)
keys = Path('docs/receipts/TEST-W3/issue-470.json')
expected = set(json.loads(keys.read_bytes()))
assert len(expected)==298

def sample():
    def get(*cmd):
        return subprocess.check_output(cmd, text=True)
    load=float(get('sysctl','-n','vm.loadavg').split()[1])
    gpu=int(re.search(r'"Device Utilization %"=(\d+)',get('ioreg','-r','-d','1','-w','0','-c','IOAccelerator'))[1])
    cpu=idle()
    return dict(time=datetime.now().isoformat(timespec='seconds'),load=load,gpu=gpu,cpuIdle=cpu)

samples=[]
def quiet():
    streak=0
    for i in range(int(os.getenv('IDLE_SAMPLES','60'))):
        q=sample()
        samples.append(q)
        (folder/'machine.json').write_text(json.dumps(samples,indent=2)+'\n')
        streak=streak+1 if q['gpu']<=15 and q['cpuIdle']>=85 else 0
        if streak>=2:
            return q
        time.sleep(2)
    raise RuntimeError('Machine still busy')

series={key:[] for key in sorted(expected)}
for i in range(3):
    q=quiet()
    print(i,q,flush=True)
    trial=folder/str(i)
    with (folder/(str(i)+'.log')).open('w') as stream:
        subprocess.run(['node','tools/front-plane/run.mjs',url,str(trial)],
            env=dict(os.environ,TIMING_KEYS=str(keys),RECORD='1'),check=True,stdout=stream,stderr=subprocess.STDOUT)
    v=json.loads((trial/'verdicts.json').read_bytes())
    assert {r['key'] for r in v['result']}==expected and v['groups']['safety']==[0,len(expected)]
    for r in v['result']:
        series[r['key']].append(r['stats']['timing'])
    print(i,v['groups']['performance'],flush=True)
    (folder/'pairs.json').write_text(json.dumps(series)+'\n')
    time.sleep(5)
survivors={k:t for k,t in series.items() if median(a-1.2*b for a,b,_ in t)>0}
(folder/'survivors.json').write_text(json.dumps(survivors,indent=2)+'\n')
print('Over budget on at least two of three isolated trials',len(survivors))
