"""Build a separate signed workflow, sharing HealthKit queries with the file version."""
import plistlib,runpy,sys,os
from pathlib import Path
base=Path(__file__).resolve().parents[1]
# The generator exposes the same action builders without touching the Mac release.
g=runpy.run_path(str(base/'Shortcuts/generate.py'),run_name='web_template')
actions=g['actions']
actions.clear()
action,text,state,date,begin_if,otherwise,end_if,find_samples,append_batch,token,subtract,types=[
    g[k] for k in ('action','text','state','date','begin_if','otherwise','end_if','find_samples','append_batch','token','subtract','types')]
questions=[]
def prompt(label):
    questions.append(dict(ActionIndex=len(actions),Category='Parameter',ParameterKey='WFTextActionText',Text=label,DefaultValue=''))
    return action('gettext','Text',WFTextActionText=text(''))
config=prompt('粘贴 OneHealth 数据中心提供的整段配对配置（地址和令牌）')
def strip(pattern):
    return action('text.replace','Updated Text',WFInput=token(config),WFReplaceTextFind=text(pattern),
                  WFReplaceTextReplace=text(''),WFReplaceTextRegularExpression=True)
url=strip(r'\|.*$')
key=strip(r'^.*\|')
action('comment',WFCommentActionText='OneHealth Web · 首个文本为配对配置，请勿分享。每日首次回看 48 小时，之后重叠 30 分钟。另回填 15 天历史。')
def request(path,doc=None,stamp=None):
    headers={'Authorization':text('Bearer ',key)}
    fields={}
    if doc:
        headers.update({'Content-Type':text('application/json'),'X-OH-Time':text(stamp)})
        fields=dict(WFHTTPBodyType='File',WFRequestVariable=text(doc),
            WFFormValues=state('WFDictionaryFieldValue',dict(WFDictionaryFieldValueItems=[])))
    items=[dict(WFItemType=0,WFKey=text(k),WFValue=v) for k,v in headers.items()]
    response=action('downloadurl','Contents of URL',WFURL=text(url,'/',path),WFHTTPMethod='POST' if doc else 'GET',
        WFHTTPHeaders=state('WFDictionaryFieldValue',dict(WFDictionaryFieldValueItems=items)),**fields)
    return action('gettext','Text',WFTextActionText=text(response))
def check(reply):
    failed=begin_if(reply,5,WFConditionalActionString=text('OH_OK'))
    action('showresult',Text=text('OneHealth Web 未确认接收，请检查地址、令牌及服务器状态。'))
    action('exit')
    end_if(failed)
now=action('date','Date',WFDateActionMode='Current Date')
today=date(now,'yyyy-MM-dd')
previous=request('daily')
def daily_match():
    return begin_if(previous,8,WFConditionalActionString=text(today))
same=daily_match()
last=action('date','Date',WFDateActionMode='Specified Date',WFDateActionDate=text(previous))
subtract(last,30)
otherwise(same)
action('nothing')
since=end_if(same)
def build(keys,query):
    payload=['{"schema":2,"batches":{']
    for i,k in enumerate(keys):append_batch(payload,i,k,query(types[k]))
    return action('gettext','Text',WFTextActionText=text(*payload,'}}'))
def daily(label):
    window=daily_match()
    find_samples(label,2,dict(Date=token(since)))
    otherwise(window)
    find_samples(label,1001,dict(Number='2',Unit=16))
    return end_if(window)
doc=build(types,daily)
populated=begin_if(doc,99,WFConditionalActionString=text('"start"'))
check(request('daily',doc,date(now,'yyyy-MM-dd HH:mm:ss')))
checkpoint=request('history')
active=begin_if(checkpoint,5,WFConditionalActionString=text('done'))
first=begin_if(checkpoint,4,WFConditionalActionString=text('new'))
action('date','Date',WFDateActionMode='Specified Date',WFDateActionDate=text(now))
otherwise(first)
action('date','Date',WFDateActionMode='Specified Date',WFDateActionDate=text(checkpoint))
upper=end_if(first)
lower=subtract(upper,15*1440)
start=subtract(lower,1)
hist=build(['SleepAnalysis','RestingHeartRate','HeartRateVariabilitySDNN','VO2Max','BodyMass','BodyFatPercentage'],
    lambda label:find_samples(label,1003,dict(Date=token(start),AnotherDate=token(upper))))
check(request('history',hist,date(lower,'yyyy-MM-dd HH:mm:ss')))
end_if(active)
otherwise(populated)
action('showresult',Text=text('没有可读取的健康记录，请检查权限。'))
end_if(populated)
result=dict(g['workflow'],WFWorkflowName='OneHealth Web',WFWorkflowImportQuestions=questions,WFWorkflowActions=actions)
Path(sys.argv[1]).write_bytes(plistlib.dumps(result,fmt=plistlib.FMT_BINARY))
