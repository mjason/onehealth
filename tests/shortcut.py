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
assert requests==[(method,path) for path in ('daily','history') for method in ('GET','POST')]
print('Shortcut pairing, URL actions, headers, branches and references passed')
