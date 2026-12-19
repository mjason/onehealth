import hashlib,json,urllib.request as u, tempfile, subprocess,os,time,pathlib,sys,plistlib
from pathlib import Path
os.chdir(Path(__file__).resolve().parents[1])
def test():
    def request(path,data=None,status=200,key=None,extra=None):
        api=path.startswith('/api')
        headers={'X-OneHealth':'1','Content-Type':'application/json'} if api or data is not None else {}
        if extra:headers.update(extra)
        if key:headers['Authorization']='Bearer '+key
        try:
            res=u.urlopen(u.Request('http://127.0.0.1:'+('18741' if api else '18742')+path,headers=headers,data=data if isinstance(data,bytes) or data is None else json.dumps(data).encode()),timeout=180)
        except u.HTTPError as e:res=e
        assert res.code==status,(path,res.code,status)
        return res.read()
    def upload(batch,key,kind='daily',stamp='2026-12-15 09:30:00',expected=200):
        req=u.Request('http://127.0.0.1:18742/apple/'+kind,data=batch if isinstance(batch,bytes) else json.dumps(batch).encode(),headers={'Authorization':'Bearer '+key,'X-OH-Time':stamp,'Content-Type':'application/json'})
        try:res=u.urlopen(req)
        except u.HTTPError as e:res=e
        assert res.code==expected,(kind,res.code)
        if expected==200:assert res.read()==b'OH_OK'
    module={'name':'unit_scale','description':'scale','source':'export const scale=x=>x*2','test':'return lib.scale(2)===4'}
    assert json.loads(request('/api/assistant/modules',module))['saved']=='lib/unit_scale'
    request('/api/assistant/modules',module,status=422)
    request('/api/assistant/modules',dict(module,version=1,test='return lib.scale(3)===5'),status=422)
    reg=json.loads(request('/api/assistant'))['modules']
    assert reg['unit_scale']['version']==1 and reg['unit_scale']['source']==module['source']
    assert json.loads(request('/api/assistant/modules',dict(module,version=1)))['version']==2
    request('/apple/daily',status=401)
    key=json.loads(request('/api/control/pair',{}))['key']
    assert request('/apple/daily',key=key)==b'new'
    def status():return json.loads(request('/api/status'))
    def bridge_code():
        ticket=json.loads(request('/api/control/bridge-qr',{}))
        assert ticket['url'].startswith('http://vpn.test:18742/apple/bridge#')
        return {'nonce':ticket['url'].split('#')[1]}
    code=bridge_code()
    request('/apple/install',code,status=410)
    token=json.loads(request('/apple/bridge-pair',code))['token']
    request('/apple/bridge-pair',code,status=410)
    request('/apple/bridge',{},status=401,key=token)
    assert request('/apple/bridge',key=token)==b'OH_BRIDGE_1'
    request('/apple/bridge',key=key,status=401)
    assert request('/apple/daily',key=key)==b'new'
    assert status()['paired'] and status()['bridgePaired']
    day='2025-06-02'
    at=1748865600000
    def sample(uid,kind,value):
        return dict(id=uid*32,kind=kind,start=at,end=at+60000,value=value)
    def bridge(samples=[],deleted=[],finish=False,status=200):
        data=dict(samples=samples,deleted=deleted,finish=finish)
        return request('/apple/bridge',data,key=token,status=status)
    bridge([sample('c','Fake',1)],status=422)
    bridge([sample('g','StepCount',1)],status=422)
    bridge([sample('e','StepCount',1)],finish=True,status=422)
    additions=[sample('a','StepCount',123),sample('b','HeartRate',81),sample('c','SleepAnalysis',3),sample('d','HeartRateVariabilitySDNN',44)]
    for _ in range(2):
        assert bridge(additions)==b'OH_OK'
    assert status()['bridgePending']
    bridge(finish=True)
    assert status()['bridgeLast'] and not status()['bridgePending']
    assert json.loads(request('/api/heart-rate/'+day))['points']==[[at,81]]
    summary=json.loads(request('/api/overview'))
    assert summary['daily'][day]['步数']==123 and summary['daily'][day]['HRV']==44
    bridge(deleted=[a['id'] for a in additions])
    bridge(finish=True)
    assert json.loads(request('/api/heart-rate/'+day))['points']==[]
    assert '步数' not in json.loads(request('/api/overview'))['daily'].get(day,{})
    request('/api/control/bridge-revoke',{})
    request('/apple/bridge',key=token,status=401)
    assert request('/apple/daily',key=key)==b'new'
    assert not status()['bridgePaired'] and status()['paired']
    print('Bridge independent pairing, validation, persistence, retry, deletion and revocation passed',flush=True)
    def qr():
        ticket=json.loads(request('/api/control/qr',{}))
        assert ticket['qr'] and ticket['url'].startswith('http://vpn.test:18742/apple/install#')
        return {'nonce':ticket['url'].split('#')[1]}
    old=qr()
    nonce=qr()
    assert status()['applePhase']=='scan'
    request('/apple/install',old,status=410)
    request('/apple/install')
    assert request('/apple/OneHealth.shortcut')==Path('resources/OneHealth Web.shortcut').read_bytes()
    config=json.loads(request('/apple/install',nonce))['config']
    assert status()['applePhase']=='claimed'
    request('/apple/install',nonce,status=410)
    assert request('/apple/daily',key=key)==b'new'
    address,newkey=config.split('|')
    assert address=='http://vpn.test:18742/apple'
    assert request('/apple/daily',key=newkey)==b'new'
    assert status()['applePhase'] is None and '已连接' in status()['appleEvent']
    request('/apple/daily',key=key,status=401)
    assert '令牌无效' in status()['appleEvent']
    key=newkey
    print('QR renewal, single claim, signed download and activation passed')
    batch={'schema':2,'batches':{'StepCount':{'source':'Apple Watch','start':'2026-12-15T08:00:00+08:00','end':'2026-12-15T08:05:00+08:00','value':'555','unit':'count'}}}
    upload(b'',key,expected=400)
    assert "0 字节" in status()['appleEvent']
    for invalid in ['',None,'not JSON','{}']:
        upload({'onehealthPayload':invalid},key,expected=400)
    assert request('/apple/daily',key=key)==b'new'
    wrapped={'onehealthPayload':json.dumps(batch)}
    upload(wrapped,key)
    assert "日常数据已保存" in status()["appleEvent"]
    upload(batch,key)
    assert request('/apple/daily',key=key)==b'2026-12-15 09:30:00'
    upload({'schema':2,'batches':{}},key,stamp='2026-12-15 10:00:00',expected=422)
    assert request('/apple/daily',key=key)==b'2026-12-15 09:30:00'
    upload(wrapped,key,'history','2026-11-30 09:30:00')
    originals=list(Path(tmp,'originals').glob('*.json'))
    assert len(originals)==1 and json.loads(originals[0].read_bytes())==batch
    assert request('/apple/history',key=key)==b'2026-11-30 09:30:00'
    assert json.loads(request('/api/overview'))['daily']['2026-12-15']['步数']==555
    def smart(digest=None,status=200):
        headers={'X-OH-Sync':'smart-v1'}
        if digest:headers['X-OH-Digest']=digest
        return request('/apple/daily',key=key,status=status,extra=headers)
    cursor=b'2026-12-15 09:30:00'
    receipt=Path(tmp,'apple.sync.json')
    saved=receipt.read_bytes()
    assert smart()==b'OH_SKIP' and request('/apple/daily',key=key)==cursor
    assert not status()['appleNext']['historyPending']
    smart('invalid',400)
    assert receipt.read_bytes()==saved
    request('/api/control/apple-now',{})
    assert status()['appleForce'] and smart()==cursor
    assert smart('0'*64)==b'OH_SEND'
    upload(b'',key,expected=400)
    assert smart()==cursor and receipt.read_bytes()==saved
    digest=hashlib.sha256(wrapped['onehealthPayload'].encode()).hexdigest()
    assert smart(digest.upper())==b'OH_SAME'
    assert not status()['appleForce'] and status()['appleNext']['historyPending']
    assert smart()==b'OH_HISTORY'
    assert request('/apple/daily',key=key)==cursor
    upload(b'',key,'history','2026-11-15 09:30:00',expected=400)
    assert smart()==b'OH_HISTORY' and request('/apple/history',key=key)==b'2026-11-30 09:30:00'
    upload(wrapped,key,'history','2026-11-15 09:30:00')
    assert smart()==b'OH_SKIP'
    assert len(list(Path(tmp,'originals').glob('*.json')))==1
    # The phone's local sample cursor is deliberately unrelated to server time.
    expired=json.loads(receipt.read_bytes())
    expired['checked']-=7200
    receipt.write_text(json.dumps(expired))
    assert smart()==cursor and status()['appleNext'] is None
    changed=json.loads(json.dumps(batch))
    changed['batches']['StepCount']['value']='600'
    raw=json.dumps(changed)
    assert smart(hashlib.sha256(raw.encode()).hexdigest())==b'OH_SEND'
    upload({'onehealthPayload':raw},key,stamp='2026-12-15 12:00:00')
    assert smart()==b'OH_HISTORY'
    assert request('/apple/daily',key=key)==b'2026-12-15 12:00:00'
    upload(wrapped,key,'history','2013-12-31 09:30:00')
    assert smart()==b'OH_SKIP' and request('/apple/history',key=key)==b'done'
    assert not status()['appleNext']['historyPending']
    print('Smart sync cooldown, force, digest, failure and history-only retry passed')
    request('/api/control/revoke',{})
    request('/apple/daily',status=401,key=key)
    request('/api/control/scope',{'metrics':['步数'],'days':30,'workouts':False})
    assert Path(tmp,'report.json').is_file()
    request('/api/control/scope',{'days':0},status=400)
    assert Path(tmp,'report.json').is_file()
    request('/api/control/scope',b'null')
    assert not Path(tmp,'report.json').exists()
    print('ingest, checkpoint, retry, revocation and MCP scope passed',flush=True)
    if len(sys.argv)>1:
        req=Path(sys.argv[1]).read_bytes()
        print(request('/api/import/zip',req),flush=True)
        d=json.loads(request('/api/overview'))
        print(len(d['daily']),len(d['workouts']),d['insights']['scores'].get('2026-12-15'))
with tempfile.TemporaryDirectory() as tmp:
    env=dict(os.environ,OH_DATA=tmp,OH_UPLOAD_URL='http://vpn.test:18742/apple',OH_BIND='127.0.0.1:18741',OH_UPLOAD_BIND='127.0.0.1:18742')
    for k in ['OH_CERT_DIR','OH_MCP_IP','DEEPSEEK_API_KEY']:env.pop(k,None)
    p=subprocess.Popen(['target/debug/onehealth-web'],env=env)
    try:
        time.sleep(1)
        assert p.poll() is None
        test()
    finally:p.terminate();p.wait()
