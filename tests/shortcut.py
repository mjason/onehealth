"""Validate Web workflow wiring without installing or running it."""
import tempfile,subprocess,sys
from pathlib import Path
import plistlib,re
with tempfile.TemporaryDirectory() as tmp:
    dest=Path(tmp,'Web.plist')
    subprocess.run([sys.executable,Path(__file__).resolve().parents[1]/'Shortcuts/web.py',dest],check=True)
    workflow=plistlib.loads(dest.read_bytes())
assert [q['ActionIndex'] for q in workflow['WFWorkflowImportQuestions']]==[0]
actions=workflow['WFWorkflowActions']
params=[a['WFWorkflowActionParameters'] for a in actions]
assert params[0]['WFTextActionText'] and workflow['WFWorkflowImportQuestions'][0]['ParameterKey']=='WFTextActionText'
split=next(p for p in params if 'WFTextCustomSeparator' in p)
assert split['WFTextCustomSeparator']=='|'
assert split['text']['WFSerializationType']=='WFTextTokenString'
assert split['text']['Value']['attachmentsByRange']['{0, 1}']['OutputUUID']==params[0]['UUID']
assert [p['WFItemSpecifier'] for p in params if 'WFItemSpecifier' in p]==['First Item','Last Item']
assert not any(a['WFWorkflowActionIdentifier'].endswith(('ask','text.match')) for a in actions)
assert 'AskEachTime' not in str(actions)
# Lock checks protect the initial connection, both Health reads and both
# uploads. Skipping a run must neither display UI nor advance the cursor.
ids=[a['WFWorkflowActionIdentifier'].removeprefix('is.workflow.actions.') for a in actions]
guards=[i for i,name in enumerate(ids) if name=='getdevicedetails']
assert guards[0]==1 and len(guards)==5
for i in guards:
    assert params[i]['WFDeviceDetail']=='Device Is Locked'
    assert ids[i+1:i+5]==['conditional','nothing','exit','conditional']
    branch=params[i+1]
    ref=branch['WFInput']['Variable']['Value']
    assert ref['OutputUUID']==params[i]['UUID']
    assert ref['Aggrandizements'][0]['CoercionItemClass']=='WFNumberContentItem'
    assert branch['WFCondition']==2 and branch['WFNumberValue']=='0'
    assert branch['WFControlFlowMode']==0 and params[i+4]['WFControlFlowMode']==2
    assert branch['GroupingIdentifier']==params[i+4]['GroupingIdentifier']
    assert ids[i+5] != 'showresult'
network=[i for i,name in enumerate(ids) if name=='downloadurl']
a,b,c,d,e=guards
assert a<network[0]<b<c<network[1]<network[2]<network[3]<d<e<network[4]
assert 'showresult' not in ids[network[0]:] and ids[-1]=='nothing'
def branch(name):
    return next(i for i,p in enumerate(params) if p.get('WFConditionalActionString',{}).get('Value',{}).get('string')==name)
skip=branch('OH_SKIP')
collect=branch('OH_HISTORY')
assert network[0]<skip<collect<b
assert ids[skip+1:skip+3]==['nothing','exit']
assert params[skip]['WFCondition']==4 and params[collect]['WFCondition']==5
assert network[1]<branch('OH_SAME')<branch('OH_SEND')<network[2]
assert params[branch('OH_SAME')]['WFCondition']==5 and params[branch('OH_SEND')]['WFCondition']==4
end=next(i for i,p in enumerate(params) if p.get('GroupingIdentifier')==params[collect]['GroupingIdentifier'] and p['WFControlFlowMode']==2)
assert network[2]<end<network[3]
hash_at=ids.index('hash')
assert c<hash_at<network[1] and params[hash_at]['WFHashType']=='SHA256'
assert params[hash_at]['UUID'] in str(params[network[1]]['WFHTTPHeaders'])
assert params[hash_at]['WFInput']['Value']['OutputUUID'] in str(params[network[2]]['WFJSONValues'])
assert 'X-OH-Digest' in str(params[network[1]]) and 'WFJSONValues' not in params[network[1]]
assert all('smart-v1' in str(params[i]['WFHTTPHeaders']) for i in network[:3])
queries=[i for i,name in enumerate(ids) if name=='filter.health.quantity']
assert any(b<i<c for i in queries) and any(d<i<e for i in queries)
assert all(b<i<c or d<i<e for i in queries)
requests=[]
stack, seen, saves, windows = [], set(), [], []
for action in workflow['WFWorkflowActions']:
    params = action['WFWorkflowActionParameters']
    for ref in re.findall(r"'OutputUUID': '([^']+)'", str(params)):
        assert ref in seen, ref
    assert params['UUID'] not in seen
    seen.add(params['UUID'])
    if 'WFControlFlowMode' in params:
        mode = params['WFControlFlowMode']
        group = params['GroupingIdentifier']
        if mode == 0:
            stack.append(group)
        else:
            assert stack[-1] == group
            if mode == 2:
                stack.pop()

    assert 'documentpicker' not in action['WFWorkflowActionIdentifier']
    if action['WFWorkflowActionIdentifier'].endswith('downloadurl'):
        headers=str(params['WFHTTPHeaders'])
        assert 'Authorization' in headers and 'Bearer ' in headers
        if params['WFHTTPMethod']=='POST':
            assert 'X-OH-Time' in headers and params['WFHTTPBodyType']=='JSON'
            assert 'WFRequestVariable' not in params
            field,=params['WFJSONValues']['Value']['WFDictionaryFieldValueItems']
            assert field['WFItemType']==0 and field['WFKey']['Value']['string']=='onehealthPayload'
            ref=field['WFValue']['Value']['attachmentsByRange']['{0, 1}']['OutputUUID']
            doc=next(p for p in workflow['WFWorkflowActions'] if p['WFWorkflowActionParameters']['UUID']==ref)
            template=doc['WFWorkflowActionParameters']['WFTextActionText']['Value']['string']
            assert template.startswith('{"schema":2,"batches":{')
            assert ('"StepCount"' in template)==params['WFURL']['Value']['string'].endswith('/daily')
        requests.append((params['WFHTTPMethod'],params['WFURL']['Value']['string'].split('/')[-1]))
assert not stack
assert requests==[('GET','daily'),('GET','daily'),('POST','daily'),('GET','history'),('POST','history')]
print('Lock guards, shortcut pairing, URL actions, headers, branches and references passed')
