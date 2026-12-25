import {CodeBlock} from "./CodeBlock.js";
import {Markdown} from "./Markdown.js";
import {Weather,readAnswer,useWeather} from "./AssistantUI.js";
import { Center, TrainingDetail, TrainingPlot } from "./Center.js";
import { useState, useEffect, useLayoutEffect, useRef, Fragment } from "./react.js";
import { createRoot } from "./react.js";
import {
  LayoutDashboard,
  Footprints,
  Moon,
  Activity,
  Settings2,
  ArrowUpRight,
  ChevronRight,
  ChevronLeft,
  HeartPulse,
  RefreshCw,
  ShieldCheck,
  ArrowUp,
  LockKeyhole,
  Database,
  CalendarDays,
  Bike,
  PersonStanding, Runner, Trail, Treadmill, Barbell, Timer, Trend, RouteLine,
} from "./icons.js";
type Row = Record<string, number>;
type Workout = {
  corosKind?: number;
  sport: string;
  source: string;
  start: string;
  minutes: number;
  bpm?: number;
  km?: number;
  kcal?: number;
};
type Data = {
  tokenLogin?: boolean;
  recaps?: Record<string,string>;
  insights?: {
    date: string;
    scores: Record<string, number>;
    nightHRV?: number;
    baselineDays: number;
    pace?: number;
    recentDays: number;
    earlierDays: number;
  };
  daily: Record<string, Row>;
  loads?: Record<string, Row>;
  units: Record<string, string>;
  workouts: Workout[];
  updated: number;
  mtls: boolean;
  assistant: boolean;
};

const nav = ["健康概览", "健康指标", "训练记录", "个人助理", "数据中心", "代码与记忆"];
const icons = [LayoutDashboard, Activity, Runner, Orbit, Settings2, Database];
const metrics = ["睡眠", "静息心率", "HRV", "步数"];
const symbols = [Moon, HeartPulse, Activity, Footprints];
const colors = ["#635bd6", "#d95b49", "#088277", "#3872d6"];
const presets = [
  "分析最近一周的睡眠",
  "回顾近期训练表现",
  "对比最近两周的跑量和睡眠",
];
const local = (t: Date) =>
  [
    t.getFullYear(),
    String(t.getMonth() + 1).padStart(2, "0"),
    String(t.getDate()).padStart(2, "0"),
  ].join("-");
const add = (s: string, n: number) => {
  let d = new Date(s + "T12:00:00");
  d.setDate(d.getDate() + n);
  return local(d);
};
const days = (s: string, n: number) =>
  Array.from({ length: n }, (_, i) => add(s, i - n + 1));
const dateOf = (w: Workout) => local(new Date(w.start));
const num = (v?: number) =>
  v == null ? "—" : v.toLocaleString("zh-CN", { maximumFractionDigits: 1 });
const duration = (v: number) =>
  Math.floor(Math.round(v * 60) / 60) +
  " 小时 " +
  (Math.round(v * 60) % 60) +
  " 分";
const format = (k: string, v?: number) =>
  v == null ? "—" : k === "睡眠" ? duration(v) : num(v);
const unit = (k: string, d: Data) =>
  k === "睡眠"
    ? ""
    : ((
        {
          "count/min": "次/分",
          ms: "ms",
          count: k === "步数" ? "步" : "次",
          h: "小时",
          degC: "°C",
        } as Record<string, string>
      )[d.units[k]] ??
      d.units[k] ??
      "");
function Orbit() {
  return (
    <svg
      width="22"
      height="22"
      viewBox="0 0 32 32"
      fill="none"
      stroke="currentColor"
      strokeWidth="2"
    >
      {[0, 60, 120].map((x) => (
        <ellipse
          key={x}
          cx="16"
          cy="16"
          rx="6.6"
          ry="14"
          transform={"rotate(" + x + " 16 16)"}
        />
      ))}
    </svg>
  );
}
function Logo() {
  return (
    <svg viewBox="0 0 40 40" width="36" height="36" fill="none">
      <rect width="40" height="40" rx="12" fill="#08695e" />
      {[0, 1, 2, 3].map((x) => (
        <path
          key={x}
          d={
            "M" +
            (8 + x * 6) +
            " " +
            [24, 29, 27, 21][x] +
            " l" +
            [3, 6, 6, 3][x] +
            " -" +
            [9, 18, 18, 9][x]
          }
          stroke="#ddffba"
          strokeWidth="4"
          strokeLinecap="round"
        />
      ))}
    </svg>
  );
}
function Spark({ values }: { values: (number | undefined)[] }) {
  const a = values.filter((v): v is number => v != null),
    min = Math.min(...a),
    range = Math.max(...a) - min || 1;
  const x = (i: number) => 3 + (i * 110) / (values.length - 1),
    y = (v: number) => 31 - (26 * (v - min)) / range;
  return (
    <svg width="116" height="36" viewBox="0 0 116 36" aria-hidden>
      {values.map((v, i) =>
        v == null ? null : (
          <Fragment key={i}>
            {values[i - 1] != null && (
              <line
                x1={x(i - 1)}
                x2={x(i)}
                y1={y(values[i - 1]!)}
                y2={y(v)}
                stroke="currentColor"
                strokeWidth="2.2"
                strokeLinecap="round"
              />
            )}
            <circle
              cx={x(i)}
              cy={y(v)}
              r={i === values.length - 1 ? 3 : 1.5}
              fill="currentColor"
            />
          </Fragment>
        ),
      )}
    </svg>
  );
}
function Chart({ d, metric, day, span, set }: { d: Data; metric: string; day: string; span:number;set:(n:number)=>void }) {
  const [focus, hover] = useState<number | null>(null);
  const dates = days(day, span),
    vals = dates.map((t) => d.daily[t]?.[metric]),
    valid = vals.filter((v) => v != null);
  const avg = valid.reduce((n, v) => n + v, 0) / valid.length;
  const sleep = metric === "睡眠",
    color = colors[metrics.indexOf(metric)] || colors[2];
  const max = Math.max(1, Math.ceil((Math.max(...valid, 0) * 1.1) / 4) * 4);
  const viewed = focus == null ? undefined : vals[focus];
  const label = focus == null ? "日均" : dates[focus]?.slice(5);
  return (
    <section className="chart">
      <div className="row">
        <h2>{metric}趋势</h2>
        <div className="seg">
          {[7, 14, 30].map((n) => (
            <button
              key={n}
              className={n === span ? "on" : ""}
              onClick={() => {
                set(n);
                hover(null);
              }}
            >
              {n} 天
            </button>
          ))}
        </div>
      </div>
      <div className="stat">
        <small>{label}</small>{" "}
        <b>
          {format(
            metric,
            focus == null ? (valid.length ? avg : undefined) : viewed,
          )}
        </b>{" "}
        {unit(metric, d)}
        <small> · {valid.length} 天有记录</small>
      </div>
      <div className="plot" onMouseLeave={() => hover(null)}>
        {[0, 1, 2, 3, 4].map((i) => (
          <div key={i} className="axis" style={{ bottom: i * 25 + "%" }}>
            <span>{num((max * i) / 4)}</span>
          </div>
        ))}
        {!valid.length && <span className="empty">这段时间没有记录</span>}
        {dates.map((t, i) => {
          let v = vals[i],
            r = d.daily[t] || {},
            parts = sleep
              ? ["深睡", "核心睡眠", "快速眼动"].map((k) => r[k] ?? 0)
              : [],
            total = parts.reduce((a, b) => a + b, 0);
          return (
            <button
              key={t}
              aria-label={t + " " + format(metric, v)}
              className="bar"
              onMouseEnter={() => hover(i)}
              onFocus={() => hover(i)}
              onClick={() => hover(i)}
            >
              {v != null && (
                <div
                  className="stack"
                  style={{ height: (100 * v) / max + "%", background: color }}
                >
                  {total > 0 &&
                    parts.map((n, j) => (
                      <i
                        key={j}
                        style={{
                          height: (n / Math.max(total, v)) * 100 + "%",
                          background: ["#5047b4", "#8880ed", "#c8c3ff"][j],
                        }}
                      />
                    ))}
                </div>
              )}
              {(span === 7 || i % Math.ceil(span / 6) === 0) && (
                <small>{t.slice(5).replace("-", "/")}</small>
              )}
            </button>
          );
        })}
      </div>
      {sleep ? (
        <div className="legend">
          {["深睡", "核心睡眠", "快速眼动"].map((k, i) => (
            <span key={k}>
              <i style={{ background: ["#5047b4", "#8880ed", "#c8c3ff"][i] }} />
              {k}
              {focus != null && d.daily[dates[focus]]?.[k] != null
                ? " " + duration(d.daily[dates[focus]][k])
                : ""}
            </span>
          ))}
        </div>
      ) : (
        <div className="legend">Apple Watch · 缺测日留空</div>
      )}
    </section>
  );
}
function Insights({
  v,
  day,
}: {
  v: NonNullable<Data["insights"]>;
  day: string;
}) {
  const today = v.date === day;
  const score = v.scores[day];
  if (!today && score == null) return null;
  return (
    <div className="insights">
      <section>
        <div className="row">
          <h2>恢复指数</h2>
          <small>OneHealth 估算</small>
        </div>
        <div className="row reading">
          <strong>
            {score ?? "—"} <small>/ 100</small>
          </strong>
          <Spark values={days(day, 14).map((t) => v.scores[t])} />
        </div>
        <p>
          {today
            ? "夜间 HRV " +
              num(v.nightHRV) +
              " ms · 基线 " +
              v.baselineDays +
              " / 28 天"
            : "Apple Watch · " + day}
        </p>
      </section>
      {today && (
        <section>
          <div className="row">
            <h2>身体衰老速度</h2>
            <small>实验性趋势</small>
          </div>
          <div className="reading">
            <strong>
              {v.pace == null ? "正在建立基线" : v.pace.toFixed(2) + " ×"}
            </strong>
          </div>
          <p>
            近 30 天 {v.recentDays} 天 · 此前 150 天 {v.earlierDays} 天 · 各需
            21 天
          </p>
          <details>
            <summary>了解指标</summary>
            <p>
              比较静息心率、睡眠和步数。1.00 ×
              表示与个人基线持平，无法测量真实的生理衰老速度。高驰数据和最大摄氧量不参与。
            </p>
          </details>
        </section>
      )}
    </div>
  );
}
function sportIcon(w:Workout) {
  if(w.corosKind===101)return Treadmill;
  if(w.sport.includes("越野"))return Trail;
  if(w.sport.includes("跑"))return Runner;
  if(w.sport.includes("骑"))return Bike;
  if(w.sport.includes("力量"))return Barbell;
  return w.sport.includes("步")?Footprints:PersonStanding;
}
function sportName(w:Workout) {
  return ({100:"户外跑",101:"室内跑",102:"越野跑",200:"骑行",402:"力量训练",900:"步行"} as Record<number,string>)[w.corosKind??-1] || w.sport;
}
function matchesSport(w:Workout, sport:string) {
  return sport==="全部" || w.sport===sport || sportName(w)===sport;
}
function WorkoutPage({workout:w, updated,recap,refresh,ask}: {ask?:(q:string)=>void;workout?:Workout; updated:number;recap?:string;refresh:()=>void}) {
  if (!w) return <section><h2>找不到这次训练</h2><p>请返回训练记录，重新选择一次训练。</p></section>;
  const pace = w.km && w.minutes>0 && w.sport.includes("跑") ? Math.round(w.minutes*60/w.km) : 0;
  const stats = [
    ...(w.km ? [["距离",w.km.toFixed(2),"km"]] : []),
    ["时长",num(w.minutes),"分钟"],
    ...(pace ? [["平均配速",Math.floor(pace/60)+"′"+String(pace%60).padStart(2,"0")+"″","/km"]] : []),
    ...(w.sport.includes("骑") && w.km && w.minutes>0 ? [["平均速度",num(w.km*60/w.minutes),"km/h"]] : []),
    ...(w.bpm ? [["平均心率",num(w.bpm),"bpm"]] : []),
    ...(w.kcal ? [["活动能量",num(w.kcal),"kcal"]] : []),
  ];
  const Icon = sportIcon(w);
  return <section className="detail">
    <div className="row">
      <h2><Icon/>{sportName(w)}</h2>
      <small>{w.source}</small>
    </div>
    <time dateTime={w.start}>{dateOf(w)} · {new Date(w.start).toLocaleTimeString("zh-CN",{hour:"2-digit",minute:"2-digit"})}</time>
    {recap && <div className="run-recap"><Trend/><div><b>跑后复盘</b>{recap}
        {ask && <button className="link" onClick={()=>ask("请结合 "+dateOf(w)+" 这次"+sportName(w)+"的复盘（训练开始时间 "+w.start+"）、近期跑步表现和今天的恢复状态，看看今天如何训练。仅给建议。")}>结合复盘问助理 <ArrowUpRight/></button>}
      </div></div>}
    <dl className="workout-stats">{stats.map(([name,value,unit])=>
      <div key={name}><dt>{name}</dt><dd>{value} <small>{unit}</small></dd></div>
    )}</dl>
    <TrainingDetail refresh={refresh} kind={w.corosKind} sport={w.sport} start={w.start} source={w.source} updated={updated}/>
  </section>;
}

function Workouts({
  items,
  mini,
  more,route,navigate,recaps,
}: {
  route: Route; navigate:(patch:Partial<Route>)=>void;
  items: Workout[];
  recaps?: Data["recaps"];
  mini?: boolean;
  more?: () => void;
}) {
  const {sport}=route;
  const [limit,set]=useState<number>(()=>history.state?.workoutLimit || 20);
  const shown=items.filter(x=>matchesSport(x,sport));
  return (
    <section className="work">
      <div className="row">
        <h2>{mini ? "最近训练" : "训练历史"}</h2>
        {mini ? (
          <button className="link" onClick={more}>
            查看全部 <ChevronRight />
          </button>
        ) : <small>{shown.length} 次</small>}
      </div>
      <div className="workgrid headings">
        <span>运动</span>
        <span>日期</span>
        <span>距离</span>
        <span>时长</span>
        <span>平均心率</span>
        <span />
      </div>
      {shown.slice(0, mini ? 4 : limit).map((w, i) => {
        const key = w.start,
          Icon = sportIcon(w);
        return (
            <button key={key}
              className="workgrid"
              onClick={() => navigate({page:2, selected:key})}
            >
              <strong>
                <i>
                  <Icon />
                </i>
                {sportName(w)}
              </strong>
              <span>{dateOf(w).slice(mini ? 5 : 0)}</span>
              <span>{w.km ? num(w.km) + " km" : "—"}</span>
              <span>{num(w.minutes)} 分钟</span>
              <span>{w.bpm ? num(w.bpm) + " bpm" : "—"}</span>
              <ChevronRight />
              {recaps?.[key] && <span className="recap-line">{recaps[key]}</span>}
            </button>
        );
      })}
      {!shown.length && <p>暂无训练记录</p>}
      {!mini && shown.length > limit && (
        <button className="link" onClick={() => {
          history.replaceState({...history.state, workoutLimit:limit+30},"");
          set(limit+30);
        }}>
          加载更多
        </button>
      )}
    </section>
  );
}
type Monitor = {
  spec:{metric:string;days:number;op:string};version:number;checked:string;code:string;previous?:string;failed:boolean;
  current:{value:number|null;unit:string;samples:number};prior:{value:number|null}
};
const operations:Record<string,string>={mean:"均值",median:"中位数",min:"最低",max:"最高",trend:"日趋势",sum:"总计"};
type Segment = number[] | [number,number[][]];
type TrainingDraft = {
  id:string; state:string; message?:string;
  draft:{date:string;sport:number;name:string;description:string;reason:string;sections:Segment[]}
};
function segmentText(s:Segment):string{
  if(Array.isArray(s[1]))return s[0]+" 组 ×（"+s[1].map(segmentText).join(" ＋ ")+"）";
  const [kind,target,value,mode,a,b]=s as number[];
  const duration=target===2?(value%60===0?value/60+" 分钟":value+" 秒"):target===3?"爬升 "+value+" 米":value+" 米";
  const format=(v:number)=>mode===2?Math.floor(v/60)+"′"+String(v%60).padStart(2,"0")+"″":String(v);
  const intensity=mode?["","心率","配速","","功率"][mode]+(b==null?"第 "+a+" 区":" "+format(a)+(a===b?"":"–"+format(b))+({1:" bpm",2:"/km",4:" W"}[mode])):"不设强度";
  return ["","热身","训练","恢复","冷身"][kind]+" · "+duration+" · "+intensity
}
function TodayCard({item,save,blocked,today}:{today:string;item:TrainingDraft;save:(v:Exchange[])=>void;blocked:boolean}){
  const [review,setReview]=useState<{ticket:string;calendar:string}|null>(null);
  const [working,work]=useState(""), [error,fail]=useState("");
  const d=item.draft;
  const active=item.state==="draft"&&d.date===today;
  async function act(action:string){
    work(action);fail("");
    try{
      const r=await fetch("/api/assistant/coros",{method:"POST",headers:{"X-OneHealth":"1","Content-Type":"application/json"},body:JSON.stringify({action,id:item.id,ticket:review?.ticket})});
      if(!r.ok)throw Error(r.status===422?"日期或健康记录已变化，请重新安排。":r.status===409?"确认已失效、日历已变化或今天已提交，请重新核对。":r.status===423||r.status===429?"同步或对话进行中，请稍后再试。":"无法核对，请检查高驰登录和网络。");
      const data=await r.json();
      if(action==="review")setReview(data);
      else{setReview(null);save(data.history)}
    }catch(e){setReview(null);fail(e instanceof Error?e.message:"连接中断，请先检查高驰日历。")}
    finally{work("")}
  }
  return <article className="today-plan">
    <div className="row"><small>高驰 · {d.date} · {["","跑步","骑行","","","越野跑"][d.sport]}</small>
      <strong>{active?"待确认":item.state==="draft"?"已过期":item.state==="superseded"?"已被新草案替换":item.state==="sent"?"已写入":item.state==="discarded"?"已放弃":"请到高驰核对"}</strong></div>
    <h3>{d.name}</h3><p>{d.description}</p>
    <ol>{d.sections.map((s,i)=><li key={i}>{segmentText(s)}</li>)}</ol>
    <div className="rationale"><Markdown text={d.reason}/></div>
    {active&&review&&<div className="calendar-review"><strong>写入前核对</strong><p>{review.calendar}</p><small>仅向高驰发送今天的日期、项目、名称、课程说明和分段。确认有效期 5 分钟。</small></div>}
    {item.state==="sent"&&<p>如需调整或删除，请在高驰 App 中操作。</p>}
    {item.state==="unknown"&&<p>尚未确认写入，请先核对高驰日历，避免重复提交。</p>}
    {active&&<div className="agent-tabs">
      <button disabled={blocked||!!working} onClick={()=>act(review?"confirm":"review")}>{working==="review"?"正在核对…":working==="confirm"?"正在提交…":review?"确认写入今天的高驰日历":"检查今日日历"}</button>
      <button disabled={blocked||!!working} onClick={()=>act("discard")}>放弃草案</button>
    </div>}
    {error&&<p role="alert">{error}</p>}
  </article>
}
type Exchange = {
  local?:boolean;context?:{parent?:number;stopped?:boolean;place?:string;usage?:{cached:number;measured:number};clock:string;temperature:number|null};
  at: string;
  question: string;
  answer: string;
  calculations: ({tool?:string;module?:string;imports?:string[];origins?:string[];code:string; result:unknown}&Partial<TrainingDraft>)[];
};
type Modules=Record<string,{
  description:string;source:string;test:string;version:number;exports:string[];
  updated:string;lastUsed:string|null;uses:number;
}>;
type AthleteProfile={
  updated?:string;
  athlete:{
    heightCm?:number;weightKg?:number;weightUpdated?:string;birthYear?:number;sex?:string;
    maxHr?:number;maxHrSource?:string;hrRule?:string;experience?:string;
    equipment:string[];weeklyDays?:number;sessionMinutes?:number;preferences:string[];healthNotes:string[];
  };
  plan:{
    primaryGoal?:string;targetDate?:string;targetMetric?:string;phase?:string;mesocycleFocus?:string;
    weekStart?:string;weeklyVolumeTarget?:string;
    weeklyBudget:{id:string;category:string;targetCount:number;doneCount:number;prescription:string;flexNote?:string}[];
    rules:string[];updated?:string;
  };
  daily:{date:string;readiness:string;context:string;slotUsed?:string;session:string;status:string;feedback?:string}[];
  injuries:{id:string;site:string;level:string;painScore?:number;status:string;since:string;updated:string;restrictions?:string;notes?:string}[];
  benchmarks:{id:string;date:string;category:string;metric:string;value:string;protocol?:string;notes?:string}[];
  logs:{id:string;date:string;kind:string;summary:string}[];
};
type ExerciseDemo={name:string;aliases:string[];english:string;youtube:string};
function matchExercises(text:string,catalog:ExerciseDemo[]){
  if(!text||!catalog.length)return [];
  const low=text.toLowerCase();
  return catalog.filter(e=>low.includes(e.name.toLowerCase())||low.includes(e.english.toLowerCase())||e.aliases.some(a=>low.includes(a.toLowerCase())));
}
function ExerciseChips({text,catalog}:{text:string;catalog:ExerciseDemo[]}){
  const hits=matchExercises(text,catalog);
  if(!hits.length)return null;
  return <div className="yt-chips" aria-label="动作视频示范">
    {hits.map(e=><a key={e.name} className="yt-chip" href={e.youtube} target="_blank" rel="noopener noreferrer" title={"在 YouTube 查看 "+e.name+"（"+e.english+"）动作示范"}>▶ {e.name}</a>)}
  </div>
}
function ProfileShelf({profile,today,exercises,onUpdate,suggest}:{
  profile:AthleteProfile|null;
  today:string;
  exercises:ExerciseDemo[];
  onUpdate:(payload:Record<string,unknown>)=>Promise<void>;
  suggest:(text:string)=>void;
}){
  const [editing,setEditing]=useState(false),[saving,setSaving]=useState(false),[err,setErr]=useState(""),[demoQuery,setDemoQuery]=useState("");
  const a=profile?.athlete,p=profile?.plan;
  const [form,setForm]=useState({
    heightCm:"",weightKg:"",maxHr:"",hrRule:"",experience:"",weeklyDays:"",sessionMinutes:"",equipment:"",preferences:"",healthNotes:""
  });
  const startEdit=()=>{
    setForm({
      heightCm:a?.heightCm!=null?String(a.heightCm):"",
      weightKg:a?.weightKg!=null?String(a.weightKg):"",
      maxHr:a?.maxHr!=null?String(a.maxHr):"",
      hrRule:a?.hrRule??"",
      experience:a?.experience??"",
      weeklyDays:a?.weeklyDays!=null?String(a.weeklyDays):"",
      sessionMinutes:a?.sessionMinutes!=null?String(a.sessionMinutes):"",
      equipment:(a?.equipment??[]).join("、"),
      preferences:(a?.preferences??[]).join("；"),
      healthNotes:(a?.healthNotes??[]).join("；"),
    });
    setErr("");setEditing(true);
  };
  const submit=async(e:React.FormEvent)=>{
    e.preventDefault();setSaving(true);setErr("");
    try{
      const splitTags=(s:string)=>s.split(/[、,，;；\n]+/).map(x=>x.trim()).filter(Boolean);
      const splitNotes=(s:string)=>s.split(/[;；\n]+/).map(x=>x.trim()).filter(Boolean);
      const num=(s:string,label:string)=>{
        const t=s.trim();
        if(!t)return null;
        const n=Number(t);
        if(!Number.isFinite(n))throw Error(label+"需填写有效数字");
        return n;
      };
      const athlete:Record<string,unknown>={
        heightCm:num(form.heightCm,"身高"),
        weightKg:num(form.weightKg,"体重"),
        maxHr:num(form.maxHr,"最大心率"),
        hrRule:form.hrRule.trim()||null,
        experience:form.experience.trim()||null,
        weeklyDays:num(form.weeklyDays,"每周可练天数"),
        sessionMinutes:num(form.sessionMinutes,"单次时长"),
        equipment:splitTags(form.equipment),
        preferences:splitNotes(form.preferences),
        healthNotes:splitNotes(form.healthNotes),
      };
      await onUpdate({action:"update_athlete",athlete});
      setEditing(false);
    }catch(ex){
      setErr(ex instanceof Error?ex.message:"保存失败，请检查数值范围");
    }finally{setSaving(false)}
  };
  const runAction=async(payload:Record<string,unknown>,msg:string)=>{
    setErr("");
    try{await onUpdate(payload)}
    catch(ex){setErr(ex instanceof Error?ex.message:msg)}
  };
  if(!profile)return <p>正在读取健康与训练档案…</p>;
  const empty=!(a?.heightCm||a?.weightKg||a?.maxHr||a?.hrRule||a?.experience||a?.equipment.length||a?.weeklyDays||a?.preferences.length||a?.healthNotes.length||p?.primaryGoal||p?.phase||p?.weeklyBudget.length||profile.daily.length||profile.injuries.length||profile.benchmarks.length||profile.logs.length);
  const statusText=(s:string)=>s==="resolved"?"已恢复":s==="monitoring"?"观察中":"活跃";
  const dailyStatus=(s:string)=>s==="done"?"已完成":s==="confirmed"?"已确认":s==="skipped"?"顺延/休息":"待确认";
  const lampCls=(l:string)=>"lamp lamp-"+(l==="红灯"?"red":l==="绿灯"?"green":"amber");
  const todayPlan=profile.daily.find(d=>d.date===today);
  const budgetTotal=p?.weeklyBudget.reduce((s,b)=>s+b.targetCount,0)??0;
  const budgetDone=p?.weeklyBudget.reduce((s,b)=>s+Math.min(b.doneCount,b.targetCount),0)??0;
  return <div className="profile-shelf">
    <div className="shelf-intro">
      <div><h3>动态教练档案 · 每日自适应</h3>
        <p>周级只管「刺激配额预算」，不绑死星期几；每天结合睡眠、心率、负荷、出差行程与心态和你现场定课。</p></div>
      <div className="profile-actions">
        <button className="secondary-btn" onClick={editing?()=>setEditing(false):startEdit}>{editing?"取消编辑":"手动编辑"}</button>
        <button onClick={()=>suggest("请结合我今天的睡眠、HRV、静息心率、近期负荷和本周剩余配额，先问我今天的精力、心态、时间与场地情况，和我一起确定今天的训练：")}>开始今日定课 <ArrowUpRight/></button>
      </div>
    </div>
    {err&&<p role="alert">{err}</p>}
    {editing&&<form className="profile-form" onSubmit={submit}>
      <label>身高 (cm)<input type="number" step="0.5" value={form.heightCm} onChange={e=>setForm({...form,heightCm:e.target.value})} placeholder="如 175"/></label>
      <label>体重 (kg)<input type="number" step="0.1" value={form.weightKg} onChange={e=>setForm({...form,weightKg:e.target.value})} placeholder="如 68.5"/></label>
      <label>最大心率 (bpm)<input type="number" value={form.maxHr} onChange={e=>setForm({...form,maxHr:e.target.value})} placeholder="如 193"/></label>
      <label>每周可练天数<input type="number" min="1" max="7" value={form.weeklyDays} onChange={e=>setForm({...form,weeklyDays:e.target.value})} placeholder="如 4"/></label>
      <label>单次可用时长 (分)<input type="number" value={form.sessionMinutes} onChange={e=>setForm({...form,sessionMinutes:e.target.value})} placeholder="如 45"/></label>
      <label>训练水平<input value={form.experience} onChange={e=>setForm({...form,experience:e.target.value})} placeholder="如 业余进阶 / 重启期"/></label>
      <label className="span2">心率/配速规则<input value={form.hrRule} onChange={e=>setForm({...form,hrRule:e.target.value})} placeholder="如 hr_zones：7天静息中位数 + 193 bpm"/></label>
      <label className="span2">可用器械与场地（顿号分隔）<input value={form.equipment} onChange={e=>setForm({...form,equipment:e.target.value})} placeholder="如 跑步机、哑铃、健身房"/></label>
      <label className="span2">训练偏好（分号分隔）<input value={form.preferences} onChange={e=>setForm({...form,preferences:e.target.value})} placeholder="如 室内优先；不预设手表区间"/></label>
      <label className="span2">ACSM 健康筛查与注意事项（分号分隔）<input value={form.healthNotes} onChange={e=>setForm({...form,healthNotes:e.target.value})} placeholder="如 季节性鼻窦炎，避开冷湿室外"/></label>
      <div className="span2 source-bar">
        <span/>
        <button type="submit" disabled={saving}>{saving?"保存中…":"保存基础档案"}</button>
      </div>
    </form>}
    {empty&&!editing?<div className="module-example">
      <span aria-hidden="true">AI</span>
      <h3>还没有建立动态教练档案</h3>
      <p>告别死板的“周一必干嘛”静态周表。告诉教练你的目标、器械和身体条件，建立本周刺激配额后，每天按你的睡眠、心率、出差与心态动态定课。</p>
      <button onClick={()=>suggest("请按 ACSM 与 NSCA-CSCS 标准帮我建档，并制定一套不绑死星期几的「本周刺激配额」，之后每天和我动态确认怎么练。")}>建立动态教练档案 <ArrowUpRight/></button>
    </div>:<>
      <div className="today-banner">
        <div className="memory-title">
          <h4>今日动态定课{today?<small> · {today}</small>:null}</h4>
          <button onClick={()=>suggest(todayPlan?"我想根据现在的状态重新调整今天的训练，目前我的精力和安排是：":"帮我看看今天的数据和本周剩余配额，和我确认一下今天怎么练最合适。")}>{todayPlan?"重新调整今日方案":"和教练确认今日方案"} <ArrowUpRight/></button>
        </div>
        {todayPlan?<div className="today-card">
          <div className="today-head">
            <span className={lampCls(todayPlan.readiness)}>{todayPlan.readiness}</span>
            {todayPlan.slotUsed&&<span className="tag">配额 · {todayPlan.slotUsed}</span>}
            <span className={"status-pill st-"+todayPlan.status}>{dailyStatus(todayPlan.status)}</span>
          </div>
          <strong>{todayPlan.session}</strong>
          <ExerciseChips text={todayPlan.session} catalog={exercises}/>
          <p className="shelf-note"><b>五维校验：</b>{todayPlan.context}</p>
          {todayPlan.feedback&&<p className="shelf-note"><b>反馈：</b>{todayPlan.feedback}</p>}
          <div className="profile-actions">
            {todayPlan.status!=="done"&&<button className="secondary-btn" onClick={()=>runAction({action:"log_daily",daily:{...todayPlan,status:"done"}},"更新失败")}>标记已完成（扣减配额）</button>}
            {todayPlan.status==="proposed"&&<button className="secondary-btn" onClick={()=>runAction({action:"log_daily",daily:{...todayPlan,status:"confirmed"}},"确认失败")}>确认执行</button>}
          </div>
        </div>:<p className="shelf-note">今天尚未与教练确认训练方案。点右上角按钮，教练会结合今日睡眠/心率/负荷/剩余配额，并询问你今天的行程与心态后再定课。</p>}
      </div>

      <div className="profile-section">
        <div className="memory-title">
          <h4>本周刺激配额（动态弹性）{budgetTotal>0?<small> · 已完成 {budgetDone}/{budgetTotal}{p?.weekStart?" · 始于 "+p.weekStart:""}</small>:null}</h4>
          <div className="profile-actions">
            {p?.weeklyBudget.length?<button className="secondary-btn" onClick={()=>runAction({action:"reset_week"},"重置失败")}>开启新一周</button>:null}
            <button onClick={()=>suggest("请结合我近期训练表现，复盘并调整我的周期目标与本周刺激配额（不要绑死星期几）。")}>调整周期配额 <ArrowUpRight/></button>
          </div>
        </div>
        {(p?.primaryGoal||p?.phase||p?.targetMetric||p?.mesocycleFocus||p?.weeklyVolumeTarget)&&<div className="plan-meta">
          {p.primaryGoal&&<div><b>核心目标：</b>{p.primaryGoal}{p.targetDate&&"（目标 "+p.targetDate+"）"}</div>}
          {p.targetMetric&&<div><b>量化指标：</b>{p.targetMetric}</div>}
          {p.phase&&<div><b>当前周期：</b>{p.phase}{p.weeklyVolumeTarget&&" · 周容量参考 "+p.weeklyVolumeTarget}</div>}
          {p.mesocycleFocus&&<div><b>中周期重点：</b>{p.mesocycleFocus}</div>}
        </div>}
        {p?.weeklyBudget.length?<div className="budget-grid">
          {p.weeklyBudget.map(slot=>{
            const pct=Math.min(100,Math.round((slot.doneCount/Math.max(1,slot.targetCount))*100));
            return <div key={slot.id} className="budget-card">
              <div className="budget-head">
                <span className="tag">{slot.category}</span>
                <b>{slot.doneCount} / {slot.targetCount} 次</b>
              </div>
              <div className="budget-bar"><i style={{width:pct+"%"}}/></div>
              <p>{slot.prescription}</p>
              {slot.flexNote&&<p className="shelf-note">弹性替代：{slot.flexNote}</p>}
              <ExerciseChips text={[slot.prescription,slot.flexNote||""].join(" ")} catalog={exercises}/>
            </div>
          })}
        </div>:<p className="shelf-empty">尚未设置本周刺激配额。</p>}
        {p?.rules.length?<p className="shelf-note"><b>动态调度约束：</b>{p.rules.join("；")}</p>:null}
      </div>

      {profile.daily.length>0&&<div className="profile-section">
        <h4>近期每日定课记录 · {profile.daily.length}</h4>
        <div className="record-list">
          {[...profile.daily].reverse().slice(0,10).map(d=><div key={d.date} className="record-item">
            <div>
              <span className={lampCls(d.readiness)}>{d.readiness}</span>
              <b>{d.date}</b>
              {d.slotUsed&&<span className="tag" style={{marginLeft:6}}>{d.slotUsed}</span>}
              <span className={"status-pill st-"+d.status}>{dailyStatus(d.status)}</span>
              <p><b>{d.session}</b></p>
              <ExerciseChips text={d.session} catalog={exercises}/>
              <p className="shelf-note">{d.context}</p>
              {d.feedback&&<p className="shelf-note">反馈：{d.feedback}</p>}
            </div>
            <button className="secondary-btn" onClick={()=>runAction({action:"delete_item",delete:{section:"daily",id:d.date}},"删除失败")}>删除</button>
          </div>)}
        </div>
      </div>}

      <div className="profile-section">
        <h4>ACSM 基础与健康筛查</h4>
        <dl className="profile-grid">
          <div><dt>身高 / 体重</dt><dd>{a?.heightCm?a.heightCm+" cm":"—"} / {a?.weightKg?a.weightKg+" kg":"—"}{a?.weightUpdated&&<small> ({a.weightUpdated})</small>}</dd></div>
          <div><dt>最大心率</dt><dd>{a?.maxHr?a.maxHr+" bpm":"—"}{a?.maxHrSource&&<small> · {a.maxHrSource}</small>}</dd></div>
          <div><dt>每周常规容量</dt><dd>{a?.weeklyDays?a.weeklyDays+" 天/周":"—"} · {a?.sessionMinutes?a.sessionMinutes+" 分钟/次":"—"}</dd></div>
          <div><dt>训练水平</dt><dd>{a?.experience||"—"}</dd></div>
          <div><dt>心率与强度规则</dt><dd>{a?.hrRule||"—"}</dd></div>
          <div><dt>可用器械与场地</dt><dd>{a?.equipment.length?a.equipment.join("、"):"—"}</dd></div>
        </dl>
        {a?.preferences.length?<p className="shelf-note"><b>偏好：</b>{a.preferences.join("；")}</p>:null}
        {a?.healthNotes.length?<p className="shelf-note"><b>健康筛查备注：</b>{a.healthNotes.join("；")}</p>:null}
      </div>

      <div className="profile-section">
        <div className="memory-title">
          <h4>伤病与疼痛交通灯跟踪 · {profile.injuries.length}</h4>
          <button onClick={()=>suggest("请更新我的伤病/疼痛跟踪状态：")}>向教练反馈伤痛 <ArrowUpRight/></button>
        </div>
        {profile.injuries.length?<div className="record-list">
          {profile.injuries.map(inj=><div key={inj.id} className="record-item">
            <div>
              <span className={lampCls(inj.level)}>{inj.level}</span>
              <b>{inj.site}</b>{inj.painScore!=null&&<span> · {inj.painScore}/10</span>}
              <small> · {statusText(inj.status)} · 始于 {inj.since}</small>
              {inj.restrictions&&<p>限制：{inj.restrictions}</p>}
              {inj.notes&&<p className="shelf-note">{inj.notes}</p>}
            </div>
            <button className="secondary-btn" onClick={()=>runAction({action:"delete_item",delete:{section:"injuries",id:inj.id}},"删除失败")}>删除</button>
          </div>)}
        </div>:<p className="shelf-note">当前无登记伤病或疼痛记录。</p>}
      </div>

      <div className="profile-section">
        <div className="memory-title">
          <h4>NSCA 测试与能力基线 · {profile.benchmarks.length}</h4>
          <button onClick={()=>suggest("请帮我登记一条新的体能测试基准成绩：")}>登记测试成绩 <ArrowUpRight/></button>
        </div>
        {profile.benchmarks.length?<div className="record-list">
          {[...profile.benchmarks].reverse().map(b=><div key={b.id} className="record-item">
            <div>
              <span className="tag">{b.category}</span>
              <b>{b.metric}：{b.value}</b><small> · {b.date}</small>
              {(b.protocol||b.notes)&&<p className="shelf-note">{[b.protocol,b.notes].filter(Boolean).join(" · ")}</p>}
            </div>
            <button className="secondary-btn" onClick={()=>runAction({action:"delete_item",delete:{section:"benchmarks",id:b.id}},"删除失败")}>删除</button>
          </div>)}
        </div>:<p className="shelf-note">尚未登记测试成绩（如 5K 计时、30 分钟阈值、深蹲估算 1RM、立定跳远、Z2 同心率配速）。</p>}
      </div>

      {profile.logs.length>0&&<div className="profile-section">
        <h4>教练跟踪日志 · {profile.logs.length}</h4>
        <div className="record-list">
          {[...profile.logs].reverse().map(l=><div key={l.id} className="record-item">
            <div>
              <span className="tag">{l.kind}</span>
              <small>{l.date}</small>
              <p>{l.summary}</p>
            </div>
            <button className="secondary-btn" onClick={()=>runAction({action:"delete_item",delete:{section:"logs",id:l.id}},"删除失败")}>删除</button>
          </div>)}
        </div>
      </div>}

      <div className="profile-section">
        <div className="memory-title">
          <h4>动作示范直达（YouTube）</h4>
          <form className="demo-search" onSubmit={e=>{
            e.preventDefault();
            const q=demoQuery.trim();if(!q)return;
            const hit=matchExercises(q,exercises)[0];
            const url=hit?hit.youtube:"https://www.youtube.com/results?search_query="+encodeURIComponent(q+" exercise proper form tutorial").replace(/%20/g,"+");
            window.open(url,"_blank","noopener,noreferrer");
          }}>
            <input value={demoQuery} onChange={e=>setDemoQuery(e.target.value)} placeholder="查任意动作，如 壶铃摆荡 / 农夫走"/>
            <button type="submit">去 YouTube 看示范</button>
          </form>
        </div>
        <div className="yt-chips">
          {exercises.slice(0,14).map(e=><a key={e.name} className="yt-chip" href={e.youtube} target="_blank" rel="noopener noreferrer" title={e.english}>▶ {e.name}</a>)}
        </div>
      </div>
    </>}
  </div>
}
function CodeShelf({modules,selected,suggest}:{modules:Modules;selected:string;suggest:(text:string)=>void}){
  const [query,search]=useState("");
  const entries=Object.entries(modules).sort((a,b)=>b[1].updated.localeCompare(a[1].updated));
  const rows=entries.filter(([name,m])=>[name,m.description,...m.exports].join(" ").toLowerCase().includes(query.trim().toLowerCase()));
  useLayoutEffect(()=>{
    if(selected)document.getElementById("module-"+selected)?.scrollIntoView({block:"nearest"});
  },[selected]);
  const create=()=>suggest("请把以下计算整理成可复用的 JavaScript 模块，验证后保存到代码库：");
  return <div className="code-shelf">
    <div className="shelf-intro">
      <div><h3>可复用模块 <small>{entries.length}</small></h3>
        <p>助理可以在新对话中导入这些函数，使用最新数据重新计算。</p></div>
      <button onClick={create}>请助理创建 <ArrowUpRight/></button>
    </div>
    {entries.length>3&&<input type="search" aria-label="搜索模块" placeholder="搜索名称、用途或函数" value={query} onChange={e=>search(e.target.value)}/>}
    {!entries.length?<div className="module-example">
      <span aria-hidden="true">&lt;/&gt;</span>
      <h3>还没有保存的模块</h3>
      <p>试试让助理把常用的计算方法保存下来。临时查询只保留在对话里。</p>
      <button onClick={()=>suggest("请写一个配速计算模块，输入距离（公里）和时长（秒），返回每公里分秒配速。测试零距离、跨分钟进位等情况，保存到代码库，再用它计算 5 公里 28 分钟的配速。")}>用配速计算试一试 <ArrowUpRight/></button>
    </div>:!rows.length?<p className="shelf-empty">没有找到匹配的模块</p>:rows.map(([name,m])=>{
      const path="lib/"+name,statement='import { modules } from "./index.js";\nconst lib = await modules.find(m => m.name === "'+name+'").load();\nexport default Object.keys(lib);';
      return <details key={name} id={"module-"+name} className="code-item" open={selected===name||undefined}>
        <summary>
          <div className="code-meta"><b>{path}</b><span>v{m.version}</span><span>{m.uses?"引用 "+m.uses+" 次":"尚未引用"}</span></div>
          <strong>{m.description}</strong>
          <div className="export-list">{m.exports.map(x=><code key={x}>{x}</code>)}</div>
        </summary>
        <div className="source-bar"><span>更新于 {new Date(m.updated).toLocaleDateString("zh-CN")}{m.lastUsed&&" · 最近引用 "+new Date(m.lastUsed).toLocaleDateString("zh-CN")}</span>
          <button onClick={()=>suggest("请导入 "+path+"，用它来")}>在对话中使用 <ArrowUpRight/></button></div>
        <CodeBlock label="导入方式" text={statement}/>
        <CodeBlock label={name+".js"} text={m.source}/>
        <div className="source-bar"><button onClick={()=>suggest("请先读取 "+path+" 的源码和测试，保留原接口，补充回归测试并改进以下内容：")}>请助理改进 <ArrowUpRight/></button></div>
        <details><summary>查看发布时的测试</summary><CodeBlock text={m.test}/></details>
      </details>
    })}
  </div>
}

function Library({panel,setPanel,children}:{panel:string;setPanel:(v:string)=>void;children:React.ReactNode}){
  return <section className="library-frame">
    <div className="library-tabs">
      {Object.entries({profile:"档案",code:"代码库",tools:"监控",lab:"研究",memory:"记忆"}).map(([key,text])=>
        <button key={key} aria-pressed={panel===key} onClick={()=>setPanel(key)}>{text}</button>)}
    </div>
    <div key={panel} className="library-body">{children}</div>
  </section>
}

function Assistant({visible,d,draft,edit,panel,setPanel}: {
  panel:string;setPanel:(p:string)=>void;
  visible:boolean; d:Data; draft:string; edit:(text:string)=>void
}) {
  const [memory,setMemory]=useState<{memories:string[];digest:string;covered:number}>({memories:[],digest:"",covered:0}),
    [serverDay,setServerDay]=useState(""),
    [modules,setModules]=useState<Modules>({}),
    [profile,setProfile]=useState<AthleteProfile|null>(null),
    [exercises,setExercises]=useState<ExerciseDemo[]>([]),
    [selectedModule,selectModule]=useState(""),
    weather=useWeather(visible&&!panel&&d.assistant),
    [partial,setPartial]=useState(""),
    [stage,setStage]=useState(""),
    [lab,setLab]=useState<Lab|null>(null),
    [tools,setTools]=useState<Record<string,Monitor>>({}),
    [history, save] = useState<Exchange[]>([]),
    [ready, loaded] = useState(false),
    [pending, setPending] = useState(false),
    [busy, wait] = useState(false),
    [error, fail] = useState(""),
    [offline, setOffline] = useState(false);
  const [leaf,selectLeaf]=useState<number|null>(null);
  const [editing,setEditing]=useState<{index:number;text:string}|null>(null);
  const [sending,setSending]=useState({text:"",parent:0,at:"",clock:""});
  const [stopping,setStopping]=useState(false);
  const active=useRef<{id:string;controller:AbortController;started:boolean}|null>(null);
  const field = useRef<HTMLTextAreaElement>(null);
  const log = useRef<HTMLDivElement>(null);
  const [showLatest,setShowLatest]=useState(false);
  const [copied,setCopied]=useState("");
  const copyText=async(id:string,text:string)=>{
    try{
      await navigator.clipboard.writeText(text);setCopied(id);
      setTimeout(()=>setCopied(old=>old===id?"":old),1600);
    }catch{fail("浏览器未允许复制，请选中文字后复制。")}
  };
  const follow = useRef(true);
  useEffect(()=>{
    const abort=new AbortController();
    fetch("/api/exercises",{headers:{"X-OneHealth":"1"},signal:abort.signal})
      .then(r=>r.ok?r.json():null).then(v=>v&&setExercises(v)).catch(()=>{});
    return ()=>abort.abort();
  },[]);
  useEffect(() => {
    if (!visible || busy) return;
    const abort = new AbortController();
    let timer:number, fetching=false;
    const refresh = async () => {
      if (fetching || abort.signal.aborted) return;
      fetching=true;
      clearTimeout(timer);
      let delay=12000;
      try {
        const res = await fetch("/api/assistant",{headers:{"X-OneHealth":"1"},signal:abort.signal});
        if (!res.ok) throw Error();
        const data = await res.json();
        if (abort.signal.aborted) return;
        setServerDay(data.today);setModules(data.modules??{});
        save(old=>old.length===data.history.length&&old.every((h,i)=>h.calculations.every((c,j)=>c.state===data.history[i].calculations[j]?.state))?old:data.history);
        setMemory({memories:data.memories,digest:data.digest,covered:data.covered});
        const monitors=await fetch("/api/monitors",{headers:{"X-OneHealth":"1"},signal:abort.signal});
        if(monitors.ok)setTools(await monitors.json());
        const research=await fetch("/api/research",{headers:{"X-OneHealth":"1"},signal:abort.signal});
        if(research.ok)setLab(await research.json());
        const prof=await fetch("/api/profile",{headers:{"X-OneHealth":"1"},signal:abort.signal});
        if(prof.ok)setProfile(await prof.json());
        loaded(true);
        setOffline(false);
        setPending(data.pending);
        if (data.pending) delay=1800;
      } catch {
        if (!abort.signal.aborted) setOffline(true);
      } finally {
        fetching=false;
        if (!abort.signal.aborted) timer=window.setTimeout(refresh,delay);
      }
    };
    refresh();
    window.addEventListener("focus",refresh);
    return ()=>{abort.abort();clearTimeout(timer);window.removeEventListener("focus",refresh)};
  },[visible,busy,d,!!panel]);
  useLayoutEffect(()=>{
    if(!visible||!log.current)return;
    follow.current=true;setShowLatest(false);
    const target=log.current;
    const resize=new ResizeObserver(()=>{if(follow.current)target.scrollTop=target.scrollHeight});
    resize.observe(target);
    return ()=>resize.disconnect();
  },[visible,!!panel]);
  // Settle streaming and completed turns before paint. Never drag a reader back down.
  useLayoutEffect(()=>{
    const el=log.current;
    if(!visible||!el)return;
    if(follow.current)el.scrollTop=el.scrollHeight;
    const away=el.scrollHeight-el.clientHeight-el.scrollTop>24;
    follow.current=!away;
    setShowLatest(away);
  },[visible,busy,pending,history,partial,stage,leaf]);
  const updateLab=async(change:object)=>{
    try{
      const res=await fetch("/api/research",{method:"POST",headers:{"X-OneHealth":"1","Content-Type":"application/json"},body:JSON.stringify(change)});
      if(!res.ok)throw Error();
      setLab(await res.json());fail("");
    }catch{fail("研究设置未更新，请检查版本后重试。")}
  };
  const changeTool=async(key:string,action:string)=>{
    try {
      const res=await fetch("/api/monitors",{method:"POST",headers:{"Content-Type":"application/json","X-OneHealth":"1"},body:JSON.stringify({key,action,version:tools[key].version})});
      if(!res.ok)throw Error();
      setTools(await res.json());fail("");
    }catch{fail("无法更新监控，请检查版本和验证状态。")}
  };
  const end=leaf??history.length;
  const parentOf=(i:number)=>Math.min(i,history[i]?.context?.parent??i);
  const stop=async()=>{
    const turn=active.current;
    if(!turn||stopping)return;
    field.current?.focus({preventScroll:true});
    setStopping(true);
    if(!turn.started){turn.controller.abort();return}
    const fallback=setTimeout(()=>turn.controller.abort(),3000);
    try{
      const res=await fetch("/api/assistant/stop",{method:"POST",headers:{"X-OneHealth":"1","Content-Type":"application/json"},body:JSON.stringify({generation:turn.id})});
      if(!res.ok)turn.controller.abort();
    }catch{turn.controller.abort()}
    finally{if(active.current!==turn)clearTimeout(fallback)}
  };
  const send=async(index?:number,replacement?:string)=>{
    const question=(replacement??draft).trim();
    if (!ready||busy||pending||offline||!d.assistant||!question||active.current)return;
    const parent=index==null?end:parentOf(index);
    const turn={id:Array.from(crypto.getRandomValues(new Uint32Array(4))).join("-"),controller:new AbortController(),started:false};
    active.current=turn;
    follow.current=true;setShowLatest(false);
    const start=new Date();
    setSending({text:question,parent,at:start.toISOString(),clock:local(start)+" "+start.toTimeString().slice(0,5)});setStopping(false);setEditing(null);
    if(index==null)edit("");
    field.current?.focus({preventScroll:true});
    wait(true);fail("");open("");setPanel("");setPartial("");setStage("正在分析…");
    try {
      const weatherId=await weather.forQuestion(question,turn.controller.signal);
      turn.controller.signal.throwIfAborted();
      const now=new Date();
      turn.started=true;
      const res=await fetch("/api/assistant",{
        signal:turn.controller.signal,method:"POST",headers:{"X-OneHealth":"1","Content-Type":"application/json","Accept":"application/x-ndjson"},
        body:JSON.stringify({question,parent,generation:turn.id,revision:history.length,weather:weatherId,utcOffsetMinutes:-now.getTimezoneOffset()})
      });
      if(!res.ok)throw Error("发送失败，请检查网络和服务状态。");
      const data=await readAnswer(res,(text,label)=>{setPartial(text);setStage(label)});
      setServerDay(data.today);setModules(data.modules??{});save(data.history);selectLeaf(null);
      const latest=data.history?.at(-1);
      if(latest?.calculations?.some((c:{tool?:string})=>c.tool==="coach_profile")){
        fetch("/api/profile",{headers:{"X-OneHealth":"1"}}).then(r=>r.ok?r.json():null).then(p=>p&&setProfile(p)).catch(()=>{});
      }
    }catch(e){
      if(!turn.controller.signal.aborted)fail(e instanceof Error?e.message:"连接失败，请重试。");
      if(index!=null)setEditing({index,text:question});
      else if(!field.current?.value)edit(question);
    }finally{active.current=null;wait(false);setStopping(false)}
  };
  const [popup,open]=useState<""|"weather">("");
  const box=useRef<HTMLDivElement>(null);
  const menu=popup;
  const toggle=(next:"weather")=>{
    if(panel)setPanel("");
    open(menu===next?"":next);
  };
  useEffect(()=>{
    if(panel!=="code")selectModule("");
    if(!visible){open("");return}
    if(panel){open("");return}
    if(!menu)return;
    const dismiss=(e:Event)=>{
      if(e instanceof KeyboardEvent?e.key==="Escape":!box.current?.contains(e.target as Node)){
        open("");if(panel)setPanel("");
      }
    };
    document.addEventListener("pointerdown",dismiss,true);
    document.addEventListener("focusin",dismiss,true);
    document.addEventListener("keydown",dismiss);
    return ()=>{document.removeEventListener("pointerdown",dismiss,true);document.removeEventListener("focusin",dismiss,true);document.removeEventListener("keydown",dismiss)};
  },[visible,menu,panel,setPanel]);
  const closeMenu=()=>{open("");if(panel)setPanel("")};
  const suggest=(text:string)=>{
    edit(draft.trim()?draft+"\n"+text:text);
    closeMenu();
    requestAnimationFrame(()=>field.current?.focus({preventScroll:true}));
  };
  if(!visible)return null;
  const path:number[]=[];
  for(let n=busy?sending.parent:end;n>0;n=parentOf(n-1))path.push(n-1);
  path.reverse();
  const children=new Map<number,number[]>();
  history.forEach((_,i)=>{const parent=parentOf(i);if(!children.has(parent))children.set(parent,[]);children.get(parent)!.push(i)});
  // The new exchange is appended at this same index when the server saves it.
  if(busy){
    path.push(history.length);
    children.set(sending.parent,[...(children.get(sending.parent)??[]),history.length]);
  }
  const switchTo=(i:number)=>{
    setEditing(null);follow.current=false;
    let n=i+1;
    while(children.has(n))n=children.get(n)!.at(-1)!+1;
    selectLeaf(n===history.length?null:n);
  };
  const usage=history.reduce((total,h)=>{const u=h.context?.usage;return {hit:total.hit+(u?.cached??0),all:total.all+(u?.measured??0)}},{hit:0,all:0});
  const greeting=ready&&!history.length&&!busy&&!pending;
  const updateProfile=async(payload:Record<string,unknown>)=>{
    const res=await fetch("/api/profile",{method:"POST",headers:{"X-OneHealth":"1","Content-Type":"application/json"},body:JSON.stringify(payload)});
    if(!res.ok)throw Error("档案保存失败，请检查字段值");
    const out=await res.json();
    if(out.profile)setProfile(out.profile);
  };
  if(panel)return <Library panel={panel} setPanel={setPanel}>
      {error&&<p role="alert">{error}</p>}
      {!ready&&<p role="status">{offline?"读取失败，正在重试…":"正在读取助理资料…"}</p>}
      {ready&&panel==="profile"&&<ProfileShelf profile={profile} today={serverDay} exercises={exercises} onUpdate={updateProfile} suggest={suggest}/>}
      {ready&&panel==="code"&&<CodeShelf modules={modules} selected={selectedModule} suggest={suggest}/>}
      {ready&&<>
      {panel==="lab"&&<div className="agent-info lab">
        {!lab?<p>正在读取研究记录…</p>:<>
          <div className="lab-head"><strong>每周自动研究</strong>
            <button role="switch" aria-checked={lab.enabled} disabled={!d.assistant&&!lab.enabled} onClick={()=>updateLab({enabled:!lab.enabled})}>{lab.enabled?"已开启":"已关闭"}</button>
          </div>
          <p>开启后最快一分钟内开始，每 7 天最多请求一次 DeepSeek，发送算法代码和开发集误差，会产生费用。关闭后仍在本机复核。{lab.last&&"上次请求于 "+lab.last}</p>
          {Object.entries(lab.studies).map(([key,t])=>{
            const run=key==="run_pace",name=run?"高驰跑步配速":"Apple Watch 睡眠",unit=run?"秒/公里":"小时";
            return <details key={key}>
              <summary>{name} · v{t.active.version}　{t.predicted==null?"样本不足":run?Math.floor(Math.round(t.predicted)/60)+"′"+String(Math.round(t.predicted)%60).padStart(2,"0")+"″ / 公里":t.predicted.toFixed(1)+" 小时"}</summary>
              <p>预测下一次有效记录 · {t.samples} 天{t.latest&&" · 截至 "+t.latest}{run&&" · 每日取 3–15 公里中最长一次"}</p>
              <p>{t.active.hypothesis}</p><CodeBlock text={t.active.code}/>
              <div className="agent-tabs">
                {t.samples<38?<span>回测还需 {38-t.samples} 个有效日期</span>:t.fresh<8?<span>下一轮还需 {8-t.fresh} 个新观测</span>:<button onClick={()=>{suggest("请用 research 参数改进 "+key+" 预测，先查看当前版本并提出假设，再回测并解释结果。")}}>请助理研究</button>}
                {t.previous&&<button onClick={()=>updateLab({target:key,version:t.active.version})}>回退至 v{t.previous.version}</button>}
              </div>
              {t.trials.map((a,i)=><details key={i}>
                <summary>{a.date} · {a.reason}</summary>
                <p>{a.hypothesis}</p>
                {a.from&&<p>{a.from} 至 {a.to} · 平均绝对误差（{unit}）</p>}
                {([a.dev,a.test,a.live]).map((row,j)=>row&&<p key={j}>{["开发 16 条","留出 8 条","新增 8 条"][j]} · {j===2?"当前":"候选"} {row[0].toFixed(2)} · 对照 {row[1].toFixed(2)} · 基准 {row[2].toFixed(2)}</p>)}
                {a.code&&<CodeBlock text={a.code}/>}
              </details>)}
            </details>
          })}
          <p>两轮误差都比现用版本和基准降低 5% 以上才启用。回测不保证未来表现，预测值不作为训练目标。</p>
        </>}
      </div>}
      {panel==="memory"&&<div className="memory-shelf">
        <div className="memory-title"><h3>长期记忆 · {memory.memories.length}</h3><button disabled={busy||pending||!!draft.trim()} onClick={()=>suggest("记住：")}>添加记忆</button></div>
        <p className="shelf-note">你明确要求记住的内容，助理会在后续对话中参考。{draft.trim()&&"请先处理输入框中的草稿，再填写记忆指令。"}</p>
        {memory.memories.length===0&&<p className="shelf-empty">还没有长期记忆。试着告诉助理「记住：我的目标是半马」。</p>}
        {memory.memories.map(m=><div key={m} className="memo"><span>{m}</span><button disabled={busy||pending||!!draft.trim()} onClick={()=>suggest("忘记："+m)}>填写移除指令</button></div>)}
        {memory.memories.length>0&&<p className="shelf-note">发送移除指令后，助理会重置摘要并停止引用此前对话，原文仍保留。</p>}
        <h3>对话摘要{memory.covered>0?" · 已压缩 "+memory.covered+" 轮":""}</h3>
        <p className="shelf-note">下次提问时，跨天或检测到城市变化会提前整理。当天累计 8 轮后保留最近 4 轮，其余归入摘要。原文仍可回看。</p>
        {memory.digest?<div className="memory-digest"><Markdown text={memory.digest}/></div>:<p className="shelf-empty">尚未生成摘要</p>}
      </div>}
      {panel==="tools"&&<div className="agent-info">
        <p>数据更新后自动复算。工具先通过模拟样本与历史窗口检查，失败时优先回退。验证只检查计算是否一致。</p>
        {!Object.keys(tools).length&&<button className="suggest" onClick={()=>{suggest("请持续监控我近 7 天的总跑量，并与前 7 天比较。")}}>试试监控每周跑量 <ArrowUpRight/></button>}
        {Object.entries(tools).map(([key,t])=><details key={key}>
          <summary>{t.spec.days} 天 · {t.spec.metric} {operations[t.spec.op]}　{t.failed?"待修复":t.current.value==null?"样本不足":t.current.value+" "+t.current.unit}</summary>
          <p>版本 {t.version} · {new Date(t.checked).toLocaleString("zh-CN")} · {t.failed?"验证失败，暂停使用":"验证通过"}</p>
          {!t.failed&&<p>有效 {t.current.samples} 天 · 前一期 {t.prior.value??"—"} {t.current.unit}</p>}
          <CodeBlock text={t.code}/>
          <div className="agent-tabs">
            <button onClick={()=>{suggest("请检查并改进监控工具 "+key+" 的实现，重新验证后说明变化。")}}>请助理改进</button>
            {t.previous&&<button onClick={()=>changeTool(key,"rollback")}>回退版本</button>}
            <button onClick={()=>changeTool(key,"stop")}>停止监控</button>
          </div>
        </details>)}
      </div>}
      <details className="library-about"><summary>数据使用与缓存</summary><p>DeepSeek 接收问题、记忆、部分历史和工具结果。对话保存在服务器。助理代码可以读取健康数据并向外部网站发送请求，展开工具调用可查看访问站点。首次读取高驰 FIT 会使用下载额度。{usage.all>0&&<> 已统计的输入缓存命中率为 {(100*usage.hit/usage.all).toFixed(1)}%。</>}</p></details>
      </>}
    </Library>
  return <div className={greeting?"chat new-chat":"chat"} role="region" aria-label="个人助理">
    <div className="messages" data-away={showLatest} ref={log} role="log" aria-live="polite"
      onScroll={e=>{const el=e.currentTarget;follow.current=el.scrollHeight-el.clientHeight-el.scrollTop<=24;setShowLatest(!follow.current)}}>
      {!ready&&!offline&&<p>正在读取对话…</p>}
      {greeting&&<div className="greeting">
        <h2>今天想聊点什么？</h2>
        {Object.keys(tools).length>0&&<div className="quick-stats">
          {Object.entries(tools).slice(0,2).map(([k,t])=><button key={k} onClick={()=>setPanel("tools")}>
            <small>{t.spec.days} 天{t.spec.metric}{operations[t.spec.op]}</small>
            <b>{t.failed?"待修复":t.current.value==null?"暂无记录":t.current.value+" "+t.current.unit}</b>
          </button>)}
        </div>}
      </div>}
      {path.map((i,j)=>{
        const live=i===history.length;
        const h:Exchange=live?{at:sending.at,question:sending.text,answer:partial,calculations:[],context:{clock:sending.clock,temperature:null}}:history[i];
        const versions=children.get(live?sending.parent:parentOf(i))!,version=versions.indexOf(i);
        const editable=!!h.question&&!h.local;
        return <Fragment key={i}>
        {(j===0||local(new Date(h.at))!==local(new Date(history[path[j-1]].at)))&&
          <small className="chat-date">{local(new Date(h.at))}</small>}
        {editing?.index===i?<div className="edit-turn">
          <textarea autoFocus aria-label="修改问题" maxLength={2000} value={editing.text} onChange={e=>setEditing({index:i,text:e.target.value})} onKeyDown={e=>{
            if(e.key==="Escape")setEditing(null);
            if(e.key==="Escape"&&busy)stop();
            if(e.key==="Enter"&&!e.shiftKey&&!e.nativeEvent.isComposing&&e.keyCode!==229){e.preventDefault();send(i,editing.text)}
          }}/>
          <div><small>从这里重新回答，保留原对话</small><button onClick={()=>setEditing(null)}>取消</button><button disabled={!editing.text.trim()||pending||offline} onClick={()=>send(i,editing.text)}>发送</button></div>
        </div>:h.question&&<div className="msg user">{h.question}
          {h.context&&<div className="message-context" aria-label="已附带的信息">
            <time title="发送时的当地时间">{h.context.clock.slice(0,16)}</time>
            {h.context.temperature!=null&&<span>{h.context.place||"天气"} {h.context.temperature}°C</span>}
          </div>}
        </div>}
        {editing?.index!==i&&(editable||versions.length>1)&&<div className="turn-actions question-actions" data-live={live} inert={busy||pending}>
          {versions.length>1&&<><button aria-label="上一个版本" disabled={!version} onClick={()=>switchTo(versions[version-1])}><ChevronLeft/></button><span>{version+1} / {versions.length}</span><button aria-label="下一个版本" disabled={version===versions.length-1} onClick={()=>switchTo(versions[version+1])}><ChevronRight/></button></>}
          {editable&&<button title="修改问题" aria-label="修改问题" onClick={()=>setEditing({index:i,text:h.question})}><svg viewBox="0 0 24 24"><path d="m4 16-1 5 5-1L21 7l-4-4zM14 6l4 4"/></svg></button>}
        </div>}
        <div className={live?"reply streaming":"reply"}>
          <div className="author" title={new Date(h.at).toLocaleString("zh-CN",{dateStyle:"short",timeStyle:"short"})}><Orbit/></div><div className="answer-body">{!h.question&&<strong>研究动态</strong>}
          {h.calculations.some(c=>c.draft)?h.calculations.map(c=>c.draft&&<TodayCard today={serverDay} key={c.id} item={c as TrainingDraft} save={save} blocked={busy||pending||offline}/>):live&&!partial?<div className="thinking" role="status">{stage}</div>:<Markdown text={h.answer} streaming={live}/>}
          {h.calculations.map((call,n)=>{
            if(call.tool==="coach_profile"){
              const rec=call.result as {saved?:string;summary?:string}|null;
              if(rec?.saved!=="profile")return null;
              const summary=rec.summary||"已更新个人健康与训练档案";
              return <button key={n} className="module-receipt" title={summary} onClick={()=>setPanel("profile")}>
                <Database/><span className="receipt-text">{summary}</span><ChevronRight/>
              </button>
            }
            const name=call.module,receipt=call.result as {saved?:string;version?:number}|null;
            if(!name||receipt?.saved!=="lib/"+name||!receipt.version||!(modules[name]?.version>=receipt.version))return null;
            return <button key={n} className="module-receipt" onClick={()=>{selectModule(name);setPanel("code")}}>
              <Database/><span className="receipt-text">已入库 <code>{receipt.saved}</code> v{receipt.version}</span><ChevronRight/>
            </button>
          })}
          {h.context?.stopped&&<small>已停止生成</small>}
          {editable&&<div className="turn-actions answer-actions">
          {h.calculations.length>0&&<details><summary>工具调用 · {h.calculations.length} 次</summary>
            {h.calculations.map((c,n)=>c.tool==="weather"?<div key={n}>天气查询 · {h.context?.place||"暂无结果"}</div>:c.tool==="coach_profile"?<div key={n}><small>coach_profile · {n+1}</small><CodeBlock lang="json" text={JSON.stringify(c.result,null,2)??"null"}/></div>:c.tool==="youtube_search"?<div key={n}><small>youtube_search · {n+1}</small><CodeBlock lang="json" text={JSON.stringify(c.result,null,2)??"null"}/></div>:<div key={n}><small>code_eval · {n+1}</small>{c.imports?.length?<p>加载模块 {c.imports.join("、")}</p>:null}{c.origins?.length?<p>已访问 {Array.from(new Set(c.origins)).join("、")}</p>:null}<CodeBlock text={c.code}/><small>{c.draft?"本地草案状态":"返回给 DeepSeek 的结果"}</small><CodeBlock lang="json" text={JSON.stringify(c.result,null,2)??"null"}/></div>)}
          </details>}
            <div className="answer-controls" data-live={live} inert={busy||pending}>
            {h.answer&&!h.calculations.some(c=>c.draft)&&<button aria-label="复制回答" title="复制回答" onClick={()=>copyText(h.at,h.answer)}>
              <svg viewBox="0 0 24 24">{copied===h.at?<path d="m5 12 4 4L19 6"/>:<><rect x="8" y="8" width="13" height="13" rx="3"/><path d="M15 5V4a1 1 0 0 0-1-1H5a2 2 0 0 0-2 2v9a1 1 0 0 0 1 1h1"/></>}</svg>
            </button>}
            <button aria-label="重新回答" title="重新回答" onClick={()=>send(i,h.question)}><RefreshCw/>{h.context?.stopped?"重新回答":""}</button>
            </div>
          </div>}
          </div>
        </div>
      </Fragment>})}
      {pending&&!busy&&<div className="reply"><div className="author"><Orbit/></div><div className="thinking" role="status">正在分析…</div></div>}
    </div>
    <div className="composer">
          {showLatest&&!menu&&!panel&&<button type="button" className="jump-latest" title="回到最新消息" aria-label="回到最新消息" onClick={()=>{follow.current=true;const el=log.current;if(el)el.scrollTop=el.scrollHeight;setShowLatest(false)}}><svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 4v16m-7-7 7 7 7-7"/></svg></button>}

      {!d.assistant&&<p className="warning">请在服务端 .env 设置 DEEPSEEK_API_KEY 并重启。</p>}
      {offline&&<p role="alert">暂时无法读取对话，正在重连…</p>}
      {error&&<p role="alert">{error}</p>}
      <div className="input-wrap" ref={box}>
        <textarea ref={field} rows={1} onClick={closeMenu} onFocus={closeMenu} aria-label="输入问题" maxLength={2000} value={draft}
          onChange={e=>edit(e.target.value)}
          onKeyDown={e=>{
            if(e.key==="Escape"&&busy)stop();
            if(e.key==="Enter"&&!e.shiftKey&&!e.nativeEvent.isComposing&&e.keyCode!==229){
              e.preventDefault();send();
            }
          }} placeholder="想聊聊今天的训练、恢复或睡眠？"/>
        <div className="input-actions">
          <Weather weather={weather} info={menu==="weather"} toggle={()=>toggle("weather")} close={closeMenu}/>
          {busy?<button type="button" className="send-chat stop-chat" aria-label="停止生成" title="停止生成 · Esc" disabled={stopping} onClick={stop}><span/></button>:<button className="send-chat" aria-label="发送给 DeepSeek" title="发送 · Shift + Enter 换行" disabled={!ready||busy||pending||offline||!d.assistant||!draft.trim()} onClick={()=>send()}><ArrowUp/></button>}
        </div>
      </div>

    </div>
    {greeting&&<div className="choices">
          {presets.map(p=><button key={p} onClick={()=>{edit(p);field.current?.focus()}}>
            {p}<ArrowUpRight/>
          </button>)}
        </div>}
  </div>
}
const paths = ["/", "/metrics", "/workouts", "/assistant", "/data", "/assistant/code"];
const panels: Record<string,string> = {
  profile: "/assistant/profile",
  code: "/assistant/code",
  tools: "/assistant/monitors",
  memory: "/assistant/memory",
  lab: "/assistant/research",
};

function readRoute() {
  const path = location.pathname.replace(/\/+$/, "") || "/";
  const panel = Object.keys(panels).find(k => panels[k] === path) || "";
  const page = panel ? 5 : (path === "/" && location.hash === "#assistant")
    ? 3 : path === "/workouts/detail" ? 2 : Math.max(0, paths.indexOf(path));
  const q = new URLSearchParams(location.search);
  const today = local(new Date()), date = q.get("date") || "";
  const day = /^\d{4}-\d\d-\d\d$/.test(date) && date <= today && add(date,0) === date ? date : today;
  const interval = Number(q.get("days"));
  const workout = q.get("workout") || "";
  return {
    page, panel, day,
    metric: page < 2 ? q.get("metric")?.slice(0,60) || "睡眠" : "睡眠",
    span: page < 2 && [14,30].includes(interval) ? interval : 7,
    sport: page === 2 ? q.get("sport")?.slice(0,60) || "全部" : "全部",
    selected: (page === 0 || page === 2) && Number.isFinite(Date.parse(workout)) ? workout : "",
  };
}
type Route = ReturnType<typeof readRoute>;
function routeUrl(r:Route) {
  const q = new URLSearchParams();
  if (r.day !== local(new Date())) q.set("date",r.day);
  if (r.page < 2 && r.metric !== "睡眠") q.set("metric",r.metric);
  if (r.page < 2 && r.span !== 7) q.set("days",String(r.span));
  if (r.page === 2 && r.sport !== "全部") q.set("sport",r.sport);
  if ((r.page === 0 || r.page === 2) && r.selected) q.set("workout",r.selected);
  const path = r.selected && (r.page===0 || r.page===2) ? "/workouts/detail" : r.page === 5 && r.panel ? panels[r.panel] : paths[r.page];
  return path + (q.size ? "?" + q.toString() : "");
}
function useRoute() {
  const [route, update] = useState(readRoute);
  useEffect(()=>{
    function sync() {
      const next = readRoute(), url = routeUrl(next);
      if (url !== location.pathname+location.search+location.hash)
        history.replaceState(history.state,"",url);
      update(next);
    }
    sync();
    window.addEventListener("popstate",sync);
    window.addEventListener("hashchange",sync);
    return ()=>{
      window.removeEventListener("popstate",sync);
      window.removeEventListener("hashchange",sync);
    };
  },[]);
  useEffect(()=>{
    document.title = (route.selected ? "训练详情" : nav[route.page])+" · OneHealth";
  },[route.page,route.selected]);
  function navigate(changes:Partial<Route>) {
    const url = routeUrl({...route,...changes});
    if (url === location.pathname+location.search) return;
    if (changes.selected) history.replaceState({...history.state,returnY:window.scrollY},"");
    history.pushState(changes.selected ? {fromWorkoutList:true} : null,"",url);
    update(readRoute());
  }
  return {route,navigate};
}

function SignIn(){
  const [token,change]=useState(""),[error,fail]=useState(""),[busy,wait]=useState(false);
  async function submit(e:React.FormEvent){
    e.preventDefault();
    if(!token.trim()||busy)return;
    if(!window.isSecureContext){fail("请使用 HTTPS 打开此页面。");return}
    wait(true);fail("");
    try{
      const res=await fetch("/api/login",{method:"POST",headers:{"Content-Type":"application/json","X-OneHealth":"1"},body:JSON.stringify({token:token.trim()})});
      if(!res.ok)throw Error(res.status===429?"尝试次数过多，请稍等一分钟。":"登录令牌无效，请重新输入。");
      const check=await fetch("/api/status",{headers:{"X-OneHealth":"1"}});
      if(!check.ok)throw Error("浏览器未保留登录状态，请检查 Cookie 设置。");
      location.reload();
    }catch(e){fail(e instanceof Error?e.message:"无法连接服务器");wait(false)}
  }
  return <div className="access-page"><form onSubmit={submit}>
    <div className="access-brand"><Logo/>OneHealth</div>
    <h1>登录健康资料库</h1>
    <p>输入服务器的 Web 登录令牌。本设备将保持登录 30 天。</p>
    <label>登录令牌<input type="password" autoComplete="current-password" placeholder="输入或粘贴令牌" required value={token} onChange={e=>change(e.target.value)}/></label>
    {error&&<p role="alert">{error}</p>}
    <button type="submit" disabled={busy||!token.trim()}>{busy?"正在验证…":"登录"}</button>
  </form></div>
}
function App() {
  const [locked,lock]=useState(false);
  const {route,navigate}=useRoute();
  const {page,day,metric,span,panel}=route;
  const destination=(next:number)=>next===page&&!route.selected?route:{...route,page:next,panel:next===5?"code":"",selected:""};
  const go=(next:number)=>navigate(destination(next));
  const date=(day:string)=>navigate({day,selected:""});
  const select=(metric:string)=>navigate({metric});
  const [d, load] = useState<Data>(),
    [err, fail] = useState(""),
    [draft, edit] = useState(""),

    [busy, spin] = useState(false);
  const today = local(new Date());
  const refresh = async () => {
    spin(true);
    try {
      const res = await fetch("/api/overview", {
        headers: { "X-OneHealth": "1" },
      });
      if(res.status===401){load(undefined);edit("");lock(true);return;}
      if (!res.ok) throw Error();
      load(await res.json());
      fail("");
    } catch {
      fail("无法读取资料库，请检查 OH_DATA 和文件权限。");
    } finally {
      spin(false);
    }
  };
  useEffect(() => {
    refresh();
    const id = setInterval(() => {
      if (!document.hidden) refresh();
    }, 60000);
    return () => clearInterval(id);
  }, []);
  const ask = (q: string) => {
    edit(q);
    go(3);
  };
  async function logout(){
    try{
      const res=await fetch("/api/logout",{method:"POST",headers:{"X-OneHealth":"1"}});
      if(!res.ok&&res.status!==401)throw Error();
      location.replace(location.origin+"/");
    }catch{fail("退出失败，请检查连接后重试。")}
  }
  const detail = !!route.selected;
  const ready = !!d;
  useEffect(()=>{
    if (!ready) return;
    if (detail) {
      window.scrollTo(0,0);
      document.querySelector<HTMLElement>("header h1")?.focus({preventScroll:true});
    } else if (history.state?.returnY != null) {
      window.scrollTo(0,history.state.returnY);
    } else window.scrollTo(0,0);
  },[ready,page,route.selected]);
  function backToList(){
    if (history.state?.fromWorkoutList) history.back();
    else navigate({page:2,selected:""});
  }
  if(locked)return <SignIn/>;
  const items = d?.workouts.filter((w) => dateOf(w) <= day) ?? [];
  const dateControl=(
            <div className="date">
              <button aria-label="前一天" onClick={() => date(add(day, -1))}>
                <ChevronLeft />
              </button>
              <label>
                <CalendarDays />
                {day === today ? "今天 · " : ""}
                {day.replaceAll("-", "/")}
                <input
                  aria-label="日期"
                  type="date"
                  value={day}
                  max={today}
                  onClick={(e) => e.currentTarget.showPicker?.()}
                  onChange={(e) => {
                    if (e.target.value && e.target.value <= today)
                      date(e.target.value);
                  }}
                />
              </label>
              <button
                aria-label="后一天"
                disabled={day >= today}
                onClick={() => date(add(day, 1))}
              >
                <ChevronRight />
              </button>
            </div>
  );
  const refreshControl=(
          <button
            className="refresh"
            onClick={refresh}
            aria-label="刷新"
            disabled={busy}
          >
            <RefreshCw />
          </button>
  );
  return (
    <>
      <aside>
        <div className="brand">
          <Logo />
          OneHealth
        </div>
        <nav>
          {[0,1,2,3,5,4].map(i => {
            const n=nav[i];
            const Icon = icons[i];
            return (
              <a
                className={page === i ? "active" : ""}
                key={n}
                href={routeUrl(destination(i))}
                aria-current={page===i?"page":undefined}
                onClick={e=>{
                  if(e.button!==0||e.metaKey||e.ctrlKey||e.shiftKey||e.altKey)return;
                  e.preventDefault();
                  go(i);
                }}
              >
                <Icon />
                <span className="nav-full">{n}</span><span className="nav-short">{["概览","指标","训练","助理","数据","代码库"][i]}</span>
              </a>
            );
          })}
        </nav>
        <div className="privacy">
          <ShieldCheck />
          <div>
            {d?.tokenLogin?"已登录":d?.mtls ? "证书已验证" : location.protocol==="https:"?"HTTPS 连接":"HTTP 连接"}
            <small>个人健康资料库</small>
          </div>
        </div>
      </aside>
      <main className={page===3?"chat-page":""}>
        {page!==3&&<header>
          {detail && <button className="link" onClick={backToList}><ChevronLeft/>返回</button>}
          <h1 tabIndex={-1}>{detail?"训练详情":nav[page]}</h1>
          {!detail && page < 4 && dateControl}
          {refreshControl}
        </header>}
        {err && <p role="alert">{err}</p>}
        {!d && !err && <p>正在读取资料库…</p>}
        {d && (
          <>
            {(page === 0 || page === 1) && (
              <>
                <div className="cards">
                  {metrics.map((k, i) => {
                    const Icon = symbols[i],
                      v = d.daily[day]?.[k],
                      prior = d.daily[add(day, -1)]?.[k];
                    return (
                      <button
                        key={k}
                        style={{ "--accent": colors[i] } as React.CSSProperties}
                        className={"metric " + (metric === k ? "chosen" : "")}
                        onClick={() => select(k)}
                      >
                        <div className="row">
                          <span>
                            <Icon />
                            {k === "HRV" ? "心率变异性" : k}
                          </span>
                          <ChevronRight />
                        </div>
                        <div className="value">
                          {k === "睡眠" && v != null ? (
                            <>
                              <b>{Math.floor(Math.round(v * 60) / 60)}</b>小时{" "}
                              <b>{Math.round(v * 60) % 60}</b>分
                            </>
                          ) : (
                            <>
                              <b>{num(v)}</b>
                              {unit(k, d)}
                            </>
                          )}
                        </div>
                        <div className="row">
                          <small title="与前一天比较">
                            {v != null && prior != null
                              ? v === prior
                                ? "持平"
                                : (v > prior ? "↑ " : "↓ ") +
                                  num(
                                    k === "睡眠"
                                      ? Math.round(Math.abs(v - prior) * 60)
                                      : Math.abs(v - prior),
                                  ) +
                                  (k === "睡眠" ? " 分钟" : "")
                              : "暂无对比"}
                          </small>
                          <Spark
                            values={days(day, 10).map((t) => d.daily[t]?.[k])}
                          />
                        </div>
                      </button>
                    );
                  })}
                </div>
                <div className="split">
                  <Chart key={metric+day+span} d={d} metric={metric} day={day} span={span} set={span=>navigate({span})} />
                  {page === 0 ? (
                    <section className="teaser">
                      <div className="waves">
                        {Array.from({ length: 24 }, (_, i) => (
                          <i
                            key={i}
                            style={{
                              transform:
                                "rotate(" +
                                i * 3 +
                                "deg) translateX(" +
                                i * 1.6 +
                                "px)",
                            }}
                          />
                        ))}
                      </div>
                      <h2>
                        <Orbit /> 个人助理
                      </h2>
                      <p>DeepSeek Flash</p>
                      <div className="prompts">
                        {presets.map((p) => (
                          <button key={p} onClick={() => ask(p)}>
                            {p}
                            <ArrowUpRight />
                          </button>
                        ))}
                      </div>
                    </section>
                  ) : (
                    <section className="metrics">
                      <h2>全部指标</h2>
                      {Object.keys(d.units)
                        .sort()
                        .map((k) => (
                          <button
                            className={metric === k ? "selected" : ""}
                            key={k}
                            onClick={() => select(k)}
                          >
                            {k}
                            <span>
                              {format(k, d.daily[day]?.[k])} {unit(k, d)}
                            </span>
                          </button>
                        ))}
                    </section>
                  )}
                </div>
              </>
            )}
            {page === 1 && metric === "睡眠" && (
              <SleepStages key={day} day={day} updated={d.updated} />
            )}
            {detail && <WorkoutPage ask={d.assistant?ask:undefined} refresh={refresh} recap={d.recaps?.[route.selected]} key={route.selected} workout={d.workouts.find(w=>w.start===route.selected)} updated={d.updated}/>}
            {!detail && page === 2 && (
              <Running daily={d.daily} key={route.sport+day} route={route} navigate={navigate} items={items} day={day} loads={d.loads?.[day]} />
            )}
            {(page === 0 || page === 1) && d.insights && (
              <Insights v={d.insights} day={day} />
            )}
            {!detail && (page === 0 || page === 2) && (
              <Workouts
                recaps={d.recaps} key={page+route.sport}
                route={route} navigate={navigate}
                items={items}
                mini={page === 0}
                more={() => go(2)}
              />
            )}
            <Assistant panel={panel} setPanel={panel=>navigate({page:panel?5:3,panel})} visible={page===3||page===5} {...{ d, draft, edit }} />
            {page === 4 && (
              <>
                <Center units={Object.keys(d.units)} refresh={refresh} />
                <section className="settings">
                  <h2>
                    <LockKeyhole /> 连接与隐私
                  </h2>
                  <p>
                    {d.tokenLogin?"登录令牌已验证 · 本设备保持登录 30 天":d.mtls
                      ? "双向 TLS · 已通过客户端证书认证"
                      : "HTTP · 未启用身份认证，请仅在受信任的网络中使用。"}
                  </p>
                  {d.tokenLogin&&<button className="signout" onClick={logout}>退出此设备</button>}
                  <h2>
                    <Database /> 健康资料库
                  </h2>
                  <p>
                    {Object.keys(d.daily).length} 天健康指标 ·{" "}
                    {d.workouts.length} 次运动
                    <br />
                    汇总更新时间{" "}
                    {new Date(d.updated * 1000).toLocaleString("zh-CN")}
                    <br />
                    Apple Watch 提供健康指标，高驰参与运动记录。Web
                    每分钟更新一次视图。
                  </p>
                  <h2>
                    <Orbit /> DeepSeek Flash
                  </h2>
                  <p>
                    {d.assistant ? "服务端已配置密钥" : "未配置服务端密钥"} ·
                    对话及计算结果保存在服务器。监控修复和已开启的自动研究也可能调用助理。
                  </p>
                </section>
              </>
            )}
          </>
        )}
      </main>
    </>
  );
}
createRoot(document.getElementById("root")!).render(<App />);

function SleepStages({ day, updated }: { day: string; updated: number }) {
  type Bar = { stage: string; begin: number; end: number };
  const [parts, set] = useState<Bar[]>([]);
  useEffect(() => {
    let live = true;
    set([]);
    fetch("/api/sleep/" + day, { headers: { "X-OneHealth": "1" } })
      .then((r) => r.json())
      .then((b) => {
        if (live && Array.isArray(b)) set(b);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [day, updated]);
  if (!parts.length) return null;
  const start = parts[0].begin,
    end = Math.max(...parts.map((b) => b.end));
  const clock = (m: number) =>
    String((Math.floor(m / 60) + 12) % 24).padStart(2, "0") +
    ":" +
    String(m % 60).padStart(2, "0");
  const pct = (v: number) => (100 * v) / (end - start) + "%";
  return (
    <section className="night">
      <div className="row">
        <h2>
          <Moon />
          睡眠分期
        </h2>
        <small>
          {clock(start)} — {clock(end)}
        </small>
      </div>
      {["清醒", "快速眼动", "核心睡眠", "深睡"].map((stage, i) => {
        const bars = parts.filter((p) => p.stage === stage);
        let minutes = 0,
          prior = 0;
        for (const b of bars) {
          minutes += Math.max(0, b.end - Math.max(prior, b.begin));
          prior = Math.max(prior, b.end);
        }
        return (
          <div className="stage" key={stage}>
            <span>{stage}</span>
            <div>
              {bars.map((p, n) => (
                <i
                  key={n}
                  title={stage + " " + clock(p.begin) + " – " + clock(p.end)}
                  style={{
                    left: pct(p.begin - start),
                    width: pct(p.end - p.begin),
                    background: ["#ee855e", "#51bbbe", "#5884d8", "#6856bf"][i],
                  }}
                />
              ))}
            </div>
            <span>{minutes} 分</span>
          </div>
        );
      })}
    </section>
  );
}
const median=(values:number[])=>{
  const a=[...values].sort((x,y)=>x-y),half=Math.floor(a.length/2);
  return a.length?(a[half]+a[a.length-1-half])/2:undefined;
};
const paceLabel=(s:number)=>Math.floor(Math.round(s)/60)+"′"+String(Math.round(s)%60).padStart(2,"0")+"″";
function RunReview({runs,daily,day,open}:{runs:Workout[];daily:Data["daily"];day:string;open:(w:Workout)=>void}){
  const last=runs[0], date=dateOf(last);
  const pace=(w:Workout)=>w.minutes*60/w.km!;
  const window=(to:string)=>runs.filter(w=>dateOf(w)>=add(to,-27)&&dateOf(w)<=to);
  const current=window(day), previous=window(add(day,-28));
  const volume=(ws:Workout[])=>ws.reduce((v,w)=>v+(w.km||0),0);
  const delta=volume(current)-volume(previous);
  const matches=runs.slice(1).filter(w=>w.source===last.source && sportName(w)===sportName(last) &&
    w.start!==last.start && dateOf(w)>=add(date,-90) && last.bpm && w.bpm && Math.abs(w.bpm-last.bpm)<=5 &&
    last.km && w.km && Math.abs(w.km/last.km-1)<=.25 && w.minutes>0);
  const baseline=matches.length>=3?median(matches.map(pace)):undefined;
  const diff=baseline&&last.minutes>0?Math.round(pace(last)-baseline):null;
  const entries=(name:string,end:string,n:number)=>days(end,n).map(d=>daily[d]?.[name]).filter(v=>v>0);
  const signals=[["睡眠","小时",Moon],["静息心率","次/分",HeartPulse],["HRV","ms",Activity]] as const;
  const measures=signals.map(([name,unit,Icon])=>{
    const a=entries(name,day,7),b=entries(name,add(day,-7),28);
    const ref=b.length>=14?median(b):undefined,now=a.length>=4?median(a):undefined;
    const change=now!=null&&ref!=null?Number((now-ref).toFixed(1)):null;
    return {name,unit,Icon,now,change,a,b};
  });
  const [sleep,rest,hrv]=measures.map(m=>m.change);
  const limited=measures.some(m=>m.change===null);
  const tip=!current.length?"所选日期前 28 天没有跑步记录。先确认同步是否完整。":
    limited?"恢复数据不足。下次跑步记录完整心率，观察相同路线上轻松跑的配速。":
    sleep!<0 && rest!>0 && hrv!<0?"近一周睡眠和 HRV 下降，静息心率上升。结合体感判断，疲惫时可安排休息。":
    diff!=null && diff>0?"最近一次在相近心率下配速较慢。下次选相似路线，保持轻松的谈话节奏，比较后半程。":
    "下次在相近路线轻松跑，记录能否持续交谈。观察多次相近心率下的配速变化。";
  return <div className="run-review">
    <div className="run-focus">
      <div className="row"><span><Trend/>相近心率下的配速</span>
        <button onClick={()=>open(last)}>查看这次跑步 <ChevronRight/></button></div>
      <div className="run-pace">{last.km && last.minutes>0?paceLabel(pace(last)):"—"} <small>/km</small>
        {baseline && last.km && <span title="可比跑步按时间排序，越高越快"><Spark values={[...matches].reverse().concat(last).map(w=>-pace(w))}/></span>}
      </div>
      <div>{date} · {sportName(last)}{last.km?" · "+last.km.toFixed(2)+" km":""}{last.bpm?" · "+num(last.bpm)+" bpm":""}</div>
      {diff!=null && baseline ? <>
        <strong>{diff===0?"与历史中位数持平": "每公里"+(diff<0?"快 ":"慢 ")+Math.abs(diff)+" 秒"}</strong>
        <div>此前 {matches.length} 次中位数 {paceLabel(baseline)}/km · 越高越快</div>
      </>:<strong>{last.km&&last.bpm?"仅有 "+matches.length+" 次可比记录，至少需要 3 次":"本次缺少距离或心率，暂不比较"}</strong>}
      <details><summary>如何选取对比记录</summary>回看本次之前 90 天，同来源、同跑步类型，平均心率相差不超过 5 bpm，距离相差不超过 25%。坡度、天气和停顿也会影响配速，单次差异不能证明能力变化。</details>
    </div>
    <div className="recovery-context">
      <div className="row"><strong><RouteLine/>近 28 天跑量</strong><small>{previous.length?"较前 28 天 "+(delta>0?"+":"")+num(delta)+" km":"前 28 天暂无记录"}</small></div>
      <div className="run-total">{num(volume(current))} <small>km　·　{current.length} 次</small></div>
      <div className="row"><strong><Timer/>恢复趋势</strong><small>近 7 天与此前 28 天中位数</small></div>
      <div className="run-signals">{measures.map(({Icon,name,unit,now,change,a,b})=>
        <div key={name} title={"近 7 天记录 "+a.length+" 天，此前 28 天记录 "+b.length+" 天"}>
          <span><Icon/>{name}</span><b>{num(now)} <small>{unit}</small></b>
          <small>{now==null?"仅 "+a.length+"/7 天":change==null?"基线不足":change===0?"持平":(change>0?"↑ ":"↓ ")+num(Math.abs(change))+" "+unit}</small>
        </div>)}</div>
      <p>{tip}</p>
    </div>
  </div>;
}

function Running({
  route,navigate,items,daily,
  day,
  loads,
}: {
  items: Workout[];
  day: string;
  daily: Data["daily"];
  loads?: Row;
  route: Route; navigate:(patch:Partial<Route>)=>void;
}) {
  const {sport}=route;
  const runs = items.filter(w => matchesSport(w,sport));
  const running = sport==="全部" ? runs.filter(w=>w.sport.includes("跑")) : runs;
  const list = running.length ? running : runs;
  const recent = list.slice(0,12).reverse();
  const isRun = !!recent.length && recent.every(w=>w.sport.includes("跑"));
  const distance = list.some(w=>w.km && w.km>0);
  const SportIcon = isRun ? (sport==="全部"||sport==="跑步"?Runner:sportIcon(recent[0])) : recent.length?sportIcon(recent[0]):Activity;
  const label = sport==="全部" ? (isRun?"跑步":"训练") : sport;

  const weeks = Array.from({ length: 8 }, (_, i) => {
    const end = add(day, (i - 7) * 7),
      start = add(end, -6);
    const week = list.filter((w) => dateOf(w) >= start && dateOf(w) <= end);
    const km = week.reduce((a, w) => a + (w.km||0), 0),
      time = week.reduce((a, w) => a + w.minutes, 0);
    return { start, end, km, time, count: week.length, amount:distance?km:time };
  });
  const peak = Math.max(...weeks.map((x) => x.amount), 1),
    latest = weeks[7];

  return (
    <section>
      <div className="row">
        <h2>
          <SportIcon />
          {label}分析
        </h2>
          <select
            aria-label="运动类型"
            value={sport}
            onChange={(e) => {
              navigate({sport:e.target.value,selected:""});

            }}
          >
            {["全部", ...new Set(items.flatMap(w=>w.sport==="跑步"?[w.sport,sportName(w)]:[sportName(w)]))].map((k) => (
              <option key={k}>{k}</option>
            ))}
          </select>
      </div>
      {isRun && <RunReview runs={list} daily={daily} day={day} open={w=>navigate({selected:w.start})}/>}
      {recent.length ? <TrainingPlot title={"最近 "+recent.length+" 次"+label}
        labels={recent.map(w=>dateOf(w)+" · "+num(w.minutes)+" 分钟")}
        open={i=>navigate({selected:recent[i].start})}
        series={[
          {name:"配速",unit:"/km",pace:true,values:recent.map(w=>isRun && w.km ? w.minutes*60/w.km : undefined)},
          {name:"距离",unit:"km",values:recent.map(w=>w.km)},
          {name:"心率",unit:"bpm",values:recent.map(w=>w.bpm)},
          {name:"时长",unit:"分钟",values:recent.map(w=>w.minutes)},
          {name:"能量",unit:"kcal",values:recent.map(w=>w.kcal)},
        ]}/> : <p>截至所选日期暂无训练记录</p>}
      <div className="row">
        <strong>{distance?"距离（km）":"时长（分钟）"}</strong>
        <small>近 8 周 · 每 7 天</small>
      </div>
      <div className="extras">
        <b>近 7 天　{num(latest.amount)} {distance?"km":"分钟"}</b>
        <span>
          {latest.count} 次 {distance && " · "+num(latest.time)+" 分钟"}
        </span>
        {Object.entries(loads || {}).map(([k, v]) => (
          <span key={k}>
            {k} <b>{num(v)}</b>
          </span>
        ))}
      </div>
      <div className="weeks">
        {weeks.map((w, i) => (
          <div
            key={w.end}
            title={
              w.start +
              " — " +
              w.end +
              " · " +
              w.count +
              " 次 · " +
              num(w.time) +
              " 分钟"
            }
          >
            <span>{num(w.amount)}</span>
            <i
              style={{
                height: (84 * w.amount) / peak,
                background: i === 7 ? "var(--green)" : undefined,
              }}
            />
            <small>{w.end.slice(5).replace("-", "/")}</small>
          </div>
        ))}
      </div>
    </section>
  );
}

type ResearchModel={version:number;code:string;hypothesis:string};
type Lab={enabled:boolean;last?:string;studies:Record<string,{
  active:ResearchModel;previous?:ResearchModel;latest?:string;predicted:number|null;samples:number;fresh:number;
  trials:{date:string;reason:string;hypothesis?:string;from?:string;to?:string;dev?:number[];test?:number[];live?:number[];code?:string}[]
}>};
