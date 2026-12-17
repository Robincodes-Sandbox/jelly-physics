from analyse import M,DATA,DEST,static,json,Counter,mean,median

def label(r):
    return '+'.join(M[k]['name'] for k in r['pair'])

def report(rows):
    moving=[r for r in rows if r['series'][0][1]]
    print('mobile',len(moving),'settled',sum(r['settle'] is not None for r in moving),'repeat',Counter(r['replay'] for r in moving))
    for k,crit in [('sleepDrift',0),('wall',0),('deltaMass',.0001),('jitter',.05),('creep',.5),('mirrorDx',1),('translated',1),('shiftDn',0),('mirrorDn',0),('layerDx',1),('layerDn',0)]:
        a=sorted((r for r in moving if abs(r[k] or 0)>crit),key=lambda r:-abs(r[k]))
        print(k,len(a),[(label(r),r[k]) for r in a[:4]])
    print('phases',Counter((k,int(q)) for r in moving for k in r['start'] for q in r['end'] if q not in r['start']))
    for r in moving[:100]:
        i,j=r['pair']
        if i==j and (M[i]['family']=='Granular' or M[i]['mu']<.01):
            print(label(r),round(r['series'][-1][9],3), r['angle'],r['settle'])
    for pair in [[2,17],[2,7],[2,3],[2,29],[2,16],[7,11],[7,16],[7,38],[2,38]]:
        r=next(r for r in moving if r['pair']==pair)
        print(label(r),r['start'],r['end'],r['deltaHeat'],r['deltaMass'],r['series'][-1][6:9])
if __name__=='__main__':
    report(json.loads((DATA/'matrix.json').read_text()))
    if (DEST/'matrix.json').exists():
        d=json.loads((DEST/'matrix.json').read_text())
        print('cadence',[(k,len(v)) for k,v in d['cadence'].items()])
        for l in d['ledger']:print('ledger',[round(v,5) for v in l.values()])
        for p in sorted(d['profiles'], key=lambda p:-p['median'])[:5]+d['profiles'][-8:]:
            print(label(p),p['median'],p['p95'],sorted(p['phases'],key=lambda x:-x[1])[:2],p['kernels'][:1])
