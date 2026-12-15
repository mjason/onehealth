"""Validate Web workflow wiring without installing or running it."""
import tempfile,subprocess,sys
from pathlib import Path
import plistlib,re
with tempfile.TemporaryDirectory() as tmp:
    dest=Path(tmp,'Web.plist')
    subprocess.run([sys.executable,Path(__file__).resolve().parents[1]/'Shortcuts/web.py',dest],check=True)
    workflow=plistlib.loads(dest.read_bytes())
assert [q['ActionIndex'] for q in workflow['WFWorkflowImportQuestions']]==[0]
for i,want in [(1,"https://vpn.test/apple"),(2,"testkey")]:
    params=workflow["WFWorkflowActions"][i]["WFWorkflowActionParameters"]
    assert params["WFReplaceTextRegularExpression"]
    assert re.sub(params["WFReplaceTextFind"]["Value"]["string"],"","https://vpn.test/apple|testkey")==want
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
            assert 'X-OH-Time' in headers and params['WFHTTPBodyType']=='File'
        requests.append((params['WFHTTPMethod'],params['WFURL']['Value']['string'].split('/')[-1]))
assert not stack
assert requests==[(method,path) for path in ('daily','history') for method in ('GET','POST')]
print('Shortcut pairing, URL actions, headers, branches and references passed')
