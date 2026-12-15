"""Build the unsigned Apple workflow. No personal data or network actions."""
from pathlib import Path
import plistlib, uuid

# Apple Shortcuts' Health picker labels are distinct from HealthKit identifiers.
types = {
    'SleepAnalysis':'Sleep', 'RestingHeartRate':'Resting Heart Rate',
    'HeartRateVariabilitySDNN':'Heart Rate Variability', 'HeartRate':'Heart Rate',
    'RespiratoryRate':'Respiratory Rate','OxygenSaturation':'Oxygen Saturation',
    'StepCount':'Steps', 'ActiveEnergyBurned':'Active Calories',
    'AppleExerciseTime':'Exercise Time', 'DistanceWalkingRunning':'Walking + Running Distance',
    'BodyMass':'Weight', 'BodyFatPercentage':'Body Fat Percentage',
    'VO2Max':'VO2 Max', 'FlightsClimbed':'Flights Climbed',
    'WalkingHeartRateAverage':'Walking Heart Rate Average',
}
actions=[]
def uid():
    return str(uuid.uuid4()).upper()
def state(t,v):
    return dict(WFSerializationType=t,Value=v)
def action(identifier, output='', **params):
    key=uid()
    actions.append(dict(WFWorkflowActionIdentifier='is.workflow.actions.'+identifier,
                        WFWorkflowActionParameters=dict(UUID=key,**params)))
    return dict(Type='ActionOutput',OutputName=output,OutputUUID=key)
def token(v):
    return state('WFTextTokenAttachment',v)
def text(*parts):
    s=''; attrs={}
    for p in parts:
        if isinstance(p,str): s+=p
        else:
            attrs['{%d, 1}'%(len(s.encode('utf-16le'))//2)]=p
            s+='\ufffc'
    return state('WFTextTokenString',dict(string=s,attachmentsByRange=attrs))
def date(value,fmt):
    return action('format.date','Formatted Date',WFDate=text(value),WFDateFormatStyle='Custom',
                  WFDateFormat=fmt,WFTimeFormatStyle='None')
def begin_if(value,condition=100,**fields):
    group=uid()
    action('conditional',GroupingIdentifier=group,WFControlFlowMode=0,WFCondition=condition,
           WFInput=dict(Type='Variable',Variable=token(value)),**fields)
    return group
def otherwise(group):
    action('conditional',GroupingIdentifier=group,WFControlFlowMode=1)
def end_if(group):
    return action('conditional','If Result',GroupingIdentifier=group,WFControlFlowMode=2)
def subtract(value,minutes):
    return action('adjustdate','Adjusted Date',WFDate=text(value),WFAdjustOperation='Subtract',
                  WFDuration=state('WFQuantityFieldValue',dict(Magnitude=minutes,Unit='min')))
def column(samples,key):
    items=action('properties.health.quantity','Health Sample Details',
                 WFContentItemPropertyName=key,WFInput=token(samples))
    if key.endswith('Date'):
        items=date(items,"yyyy-MM-dd'T'HH:mm:ssXXXXX")
    return action('text.combine','Combined Text',text=token(items),
                  WFTextSeparator='Custom',WFTextCustomSeparator='\n')
def dictionary(fields):
    items=[dict(WFItemType=0,WFKey=text(k),WFValue=text(v)) for k,v in fields.items()]
    return action('dictionary','Dictionary',WFItems=state('WFDictionaryFieldValue',dict(WFDictionaryFieldValueItems=items)))

action('comment',WFCommentActionText='OneHealth Sync v2.3 · 每次另补 15 天历史，优先恢复与心肺指标。 首次和每天首次回看 48 小时，其余从上次开始前 30 分钟补齐。无需修改保存目录。Mac 自动接收默认「快捷指令」文件夹中的健康文件。')
now=action('date','Date',WFDateActionMode='Current Date')
timestamp=date(now,'yyyy-MM-dd-HHmmss')
today=date(now,'yyyy-MM-dd')
cursor='OneHealth-Sync-v2.txt'
marker=action('documentpicker.open','File',WFGetFilePath=cursor,WFFileErrorIfNotFound=False,WFGetFolderContents=False)
previous=action('gettext','Text',WFTextActionText=text(marker))
def find_samples(label,op,values):
    rows=[dict(Bounded=True,Operator=4,Property='Type',Removable=False,
               Values=dict(Enumeration=state('WFStringSubstitutableState',label))),
          dict(Bounded=True,Operator=op,Property='Start Date',Removable=True,Values=values)]
    return action('filter.health.quantity','Health Samples',
        WFContentItemFilter=state('WFContentPredicateTableTemplate',
            dict(WFActionParameterFilterPrefix=1,WFContentPredicateBoundedDate=False,WFActionParameterFilterTemplates=rows)),
        WFContentItemLimitEnabled=False)

def append_batch(payload,i,identifier,found):
    # Project whole lists in order. Empty sets must not prompt for missing input.
    count=action('count','Count',Input=token(found),WFCountType='Items')
    group=begin_if(count,2,WFNumberValue='0')
    fields={key.split()[0].lower():column(found,key) for key in
            ['Start Date','End Date','Value','Source'] + ([] if identifier=='SleepAnalysis' else ['Unit'])}
    sample=dictionary(fields)
    action('detect.text','Text',WFInput=token(sample))
    otherwise(group)
    action('gettext','Text',WFTextActionText=text('{}'))
    combined=end_if(group)
    payload.extend([(',' if i else '')+'"'+identifier+'":',combined])

same=begin_if(previous,8,WFConditionalActionString=text(today))
last=action('date','Date',WFDateActionMode='Specified Date',WFDateActionDate=text(previous))
subtract(last,30)
otherwise(same)
action('nothing')
since=end_if(same)
payload=['{"schema":2,"batches":{']
for i,(identifier,label) in enumerate(types.items()):
    # A missing or empty checkpoint uses Health's own relative-date predicate.
    window=begin_if(previous,8,WFConditionalActionString=text(today))
    find_samples(label,2,dict(Date=token(since)))
    otherwise(window)
    find_samples(label,1001,dict(Number='2',Unit=16))
    found=end_if(window)
    append_batch(payload,i,identifier,found)
payload.append('}}')
doc=action('gettext','Text',WFTextActionText=text(*payload))
has_samples=begin_if(doc,99,WFConditionalActionString=text('"start"'))
action('comment',WFCommentActionText='健康数据 · 保持默认「快捷指令」文件夹，Mac 将自动移入 OneHealth/apple。')
filename=text('OneHealth-',timestamp,'.json')
named=action('setitemname','Renamed Item',WFInput=token(doc),WFName=filename,WFDontIncludeFileExtension=False)
saved=action('documentpicker.save','Saved File',WFInput=token(named),WFAskWhereToSave=False,
       WFSaveFileOverwrite=False)
# Commit the run START time only after the data file has been written.
success=begin_if(saved)
action('comment',WFCommentActionText='同步进度 · 保持默认「快捷指令」文件夹，请勿改为 apple。')
stamp=date(now,'yyyy-MM-dd HH:mm:ss')
action('documentpicker.save','Saved File',WFInput=token(stamp),WFAskWhereToSave=False,
       WFFileDestinationPath=text(cursor),WFSaveFileOverwrite=True)
# Backfill only after a successful live export. An empty historical window
# can then advance across gaps without mistaking a locked phone for a gap.
action('comment',WFCommentActionText='历史回填 · 每次往前补 15 天，独立记录进度。日常增量已保存。')
history_path='OneHealth-History-v1.txt'
file=action('documentpicker.open','File',WFGetFilePath=history_path,WFFileErrorIfNotFound=False,WFGetFolderContents=False)
checkpoint=action('gettext','Text',WFTextActionText=text(file))
active=begin_if(checkpoint,4,WFConditionalActionString=text('done'))
action('nothing')
otherwise(active)
resume=begin_if(checkpoint)
action('date','Date',WFDateActionMode='Specified Date',WFDateActionDate=text(checkpoint))
otherwise(resume)
action('date','Date',WFDateActionMode='Specified Date',WFDateActionDate=text(now))
upper=end_if(resume)
lower=subtract(upper,15*1440)
# Overlap one minute even if the date predicates exclude both endpoints.
query_start=subtract(lower,1)
history=['{"schema":2,"batches":{']
for i,key in enumerate(('SleepAnalysis','RestingHeartRate','HeartRateVariabilitySDNN',
                        'VO2Max','BodyMass','BodyFatPercentage')):
    found=find_samples(types[key],1003,dict(Date=token(query_start),AnotherDate=token(upper)))
    append_batch(history,i,key,found)
history.append('}}')
backfill=action('gettext','Text',WFTextActionText=text(*history))
populated=begin_if(backfill,99,WFConditionalActionString=text('"start"'))
batch=action('setitemname','Renamed Item',WFInput=token(backfill),
             WFName=text('OneHealth-History-',timestamp,'.json'),WFDontIncludeFileExtension=False)
action('documentpicker.save','Saved File',WFInput=token(batch),WFAskWhereToSave=False,WFSaveFileOverwrite=False)
otherwise(populated)
action('gettext','Text',WFTextActionText=text('empty'))
committed=end_if(populated)
advance=begin_if(committed)
next_stamp=date(lower,'yyyy-MM-dd HH:mm:ss')
finished=begin_if(next_stamp,8,WFConditionalActionString=text('2013-'))
action('gettext','Text',WFTextActionText=text('done'))
otherwise(finished)
action('gettext','Text',WFTextActionText=text(next_stamp))
progress=end_if(finished)
action('documentpicker.save','Saved File',WFInput=token(progress),WFAskWhereToSave=False,
       WFFileDestinationPath=text(history_path),WFSaveFileOverwrite=True)
end_if(advance)
end_if(active)
otherwise(success)
action('showresult',Text=text('OneHealth 未保存健康文件，进度未更新。'))
end_if(success)
otherwise(has_samples)
action('showresult',Text=text('OneHealth 未读取到健康样本，未更新进度。请检查健康读取权限和近期是否有记录。'))
end_if(has_samples)
workflow=dict(WFWorkflowName='OneHealth Sync',WFWorkflowActions=actions,WFWorkflowTypes=[],
              WFWorkflowImportQuestions=[],WFWorkflowInputContentItemClasses=[],
              WFWorkflowIcon=dict(WFWorkflowIconStartColor=4291338239,WFWorkflowIconGlyphNumber=61440),
              WFWorkflowClientVersion='4033.0.4.3',WFWorkflowMinimumClientVersion=900,WFWorkflowMinimumClientVersionString='900')
if __name__ == "__main__":
    Path(__file__).with_name('OneHealth.plist').write_bytes(plistlib.dumps(workflow,fmt=plistlib.FMT_BINARY))
    print(len(actions),'actions')
