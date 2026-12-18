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
    return action('gettext','Text',WFTextActionText='请粘贴 OneHealth 配对配置')
config=prompt('粘贴 OneHealth 数据中心提供的整段配对配置（地址和令牌）')
def skip_if_locked():
    # Device Is Locked is numeric (0/1). Do not test for "has a value":
    # the unlocked state is a value too. Exit without showing a dialog.
    locked=action('getdevicedetails','Device Is Locked',WFDeviceDetail='Device Is Locked')
    number=dict(locked,Aggrandizements=[dict(Type='WFCoercionVariableAggrandizement',
                                             CoercionItemClass='WFNumberContentItem')])
    group=begin_if(number,2,WFNumberValue='0')
    action('nothing')
    action('exit')
    end_if(group)

# The first Text action must remain the import question. Check before
# contacting the server, so a locked run does not activate a pending token.
skip_if_locked()
def stop(message):
    action('showresult',Text=text(message))
    action('exit')
# Keep the import answer in a persistent Text action. Do not feed an empty
# match or an optional action result into a required text parameter.
missing='请编辑 OneHealth Web，把扫码领取的整段配置粘贴到第一个「文本」中，保存后再运行。'
configured=begin_if(config,99,WFConditionalActionString=text('/apple|'))
action('nothing')
otherwise(configured)
stop(missing)
end_if(configured)
parts=action('text.split','Split Text',text=text(config),WFTextSeparator='Custom',WFTextCustomSeparator='|')
def require_count(value,kind,expected):
    count=action('count','Count',Input=token(value),WFCountType=kind)
    wrong=begin_if(count,5,WFNumberValue=str(expected))
    stop(missing)
    end_if(wrong)
require_count(parts,'Items',2)
url=action('getitemfromlist','Item from List',WFInput=token(parts),WFItemSpecifier='First Item')
key=action('getitemfromlist','Item from List',WFInput=token(parts),WFItemSpecifier='Last Item')
for value in (url,key):
    absent=begin_if(value,101)
    stop(missing)
    end_if(absent)
require_count(key,'Characters',64)
secure=begin_if(config,8,WFConditionalActionString=text('https://'))
action('nothing')
otherwise(secure)
private=begin_if(config,8,WFConditionalActionString=text('http://'))
action('nothing')
otherwise(private)
stop(missing)
end_if(private)
end_if(secure)
action('comment',WFCommentActionText='OneHealth Web · 智能同步版 · 自动化可选择打开 App 时运行。锁屏跳过，服务器决定是否采集。首个文本为配对配置，请勿分享。每日首次回看 48 小时，之后重叠 30 分钟。另回填 15 天历史。')
def request(path,doc=None,stamp=None,digest=None):
    headers={'Authorization':text('Bearer ',key)}
    if path=='daily':headers['X-OH-Sync']=text('smart-v1')
    if digest:headers['X-OH-Digest']=text(digest)
    fields={}
    if doc:
        headers.update({'Content-Type':text('application/json'),'X-OH-Time':text(stamp)})
        # iOS can silently send zero bytes when a Text output is used as a File.
        payload=dict(WFItemType=0,WFKey=text('onehealthPayload'),WFValue=text(doc))
        fields=dict(WFHTTPBodyType='JSON',WFJSONValues=state('WFDictionaryFieldValue',
            dict(WFDictionaryFieldValueItems=[payload])))
    items=[dict(WFItemType=0,WFKey=text(k),WFValue=v) for k,v in headers.items()]
    response=action('downloadurl','Contents of URL',WFURL=text(url,'/',path),WFHTTPMethod='POST' if doc else 'GET',
        WFHTTPHeaders=state('WFDictionaryFieldValue',dict(WFDictionaryFieldValueItems=items)),**fields)
    return action('gettext','Text',WFTextActionText=text(response))
def silent_stop():
    action('nothing')
    action('exit')
def check(reply):
    failed=begin_if(reply,5,WFConditionalActionString=text('OH_OK'))
    silent_stop()
    end_if(failed)
now=action('date','Date',WFDateActionMode='Current Date')
today=date(now,'yyyy-MM-dd')
previous=request('daily')
offline=begin_if(previous,101)
silent_stop()
end_if(offline)
skip=begin_if(previous,4,WFConditionalActionString=text('OH_SKIP'))
silent_stop()
end_if(skip)
# A failed historical batch can be retried without re-reading today's data.
collect=begin_if(previous,5,WFConditionalActionString=text('OH_HISTORY'))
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
skip_if_locked()
doc=build(types,daily)
# Ignore a batch if the phone locked while samples were being collected.
skip_if_locked()
populated=begin_if(doc,99,WFConditionalActionString=text('"start"'))
digest=action('hash','Hash',WFHashType='SHA256',WFInput=token(doc))
decision=request('daily',digest=digest)
changed=begin_if(decision,5,WFConditionalActionString=text('OH_SAME'))
send=begin_if(decision,4,WFConditionalActionString=text('OH_SEND'))
check(request('daily',doc,date(now,'yyyy-MM-dd HH:mm:ss')))
otherwise(send)
silent_stop()
end_if(send)
end_if(changed)
otherwise(populated)
silent_stop()
end_if(populated)
end_if(collect)

checkpoint=request('history')
missing_history=begin_if(checkpoint,101)
silent_stop()
end_if(missing_history)
active=begin_if(checkpoint,5,WFConditionalActionString=text('done'))
first=begin_if(checkpoint,4,WFConditionalActionString=text('new'))
action('date','Date',WFDateActionMode='Specified Date',WFDateActionDate=text(now))
otherwise(first)
action('date','Date',WFDateActionMode='Specified Date',WFDateActionDate=text(checkpoint))
upper=end_if(first)
lower=subtract(upper,15*1440)
start=subtract(lower,1)
skip_if_locked()
hist=build(['SleepAnalysis','RestingHeartRate','HeartRateVariabilitySDNN','VO2Max','BodyMass','BodyFatPercentage'],
    lambda label:find_samples(label,1003,dict(Date=token(start),AnotherDate=token(upper))))
skip_if_locked()
check(request('history',hist,date(lower,'yyyy-MM-dd HH:mm:ss')))
end_if(active)
# Avoid returning server text or health samples to the calling automation.
action('nothing')
result=dict(g['workflow'],WFWorkflowName='OneHealth Web',WFWorkflowImportQuestions=questions,WFWorkflowActions=actions)
Path(sys.argv[1]).write_bytes(plistlib.dumps(result,fmt=plistlib.FMT_BINARY))
