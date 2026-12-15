import { Center, TrainingDetail } from "./Center.js";
import { useState, useEffect, useRef, Fragment } from "./react.js";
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
  Send,
  LockKeyhole,
  Database,
  CalendarDays,
  Bike,
  PersonStanding,
} from "./icons.js";
type Row = Record<string, number>;
type Workout = {
  sport: string;
  source: string;
  start: string;
  minutes: number;
  bpm?: number;
  km?: number;
  kcal?: number;
};
type Data = {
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

const nav = ["健康概览", "健康指标", "训练记录", "个人助理", "数据中心"];
const icons = [LayoutDashboard, Activity, Footprints, Orbit, Settings2];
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
function Workouts({
  items,
  mini,
  more,route,navigate,
}: {
  route: Route; navigate:(patch:Partial<Route>)=>void;
  items: Workout[];
  mini?: boolean;
  more?: () => void;
}) {
  const {sport,selected}=route;
  const [count,set]=useState(20);
  const shown=items.filter(x=>sport==="全部"||x.sport===sport);
  const limit=Math.max(count,selected?shown.findIndex(w=>w.start===selected)+1:0);
  const active=useRef<HTMLButtonElement>(null);
  useEffect(()=>{
    if(selected)active.current?.scrollIntoView({block:"center"});
  },[selected]);
  return (
    <section className="work">
      <div className="row">
        <h2>{mini ? "最近训练" : "训练历史"}</h2>
        {mini ? (
          <button className="link" onClick={more}>
            查看全部 <ChevronRight />
          </button>
        ) : (
          <select
            aria-label="运动类型"
            value={sport}
            onChange={(e) => {
              navigate({sport:e.target.value,selected:""});
              set(20);
            }}
          >
            {["全部", ...new Set(items.map((w) => w.sport))].map((k) => (
              <option key={k}>{k}</option>
            ))}
          </select>
        )}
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
          Icon = w.sport.includes("跑")
            ? Footprints
            : w.sport.includes("骑")
              ? Bike
              : PersonStanding;
        return (
          <Fragment key={key}>
            <button
              className="workgrid"
              ref={selected===key?active:null}
              onClick={() => navigate({selected:key===selected?"":key})}
              aria-expanded={key === selected}
            >
              <strong>
                <i>
                  <Icon />
                </i>
                {w.sport}
              </strong>
              <span>{dateOf(w).slice(mini ? 5 : 0)}</span>
              <span>{w.km ? num(w.km) + " km" : "—"}</span>
              <span>{num(w.minutes)} 分钟</span>
              <span>{w.bpm ? num(w.bpm) + " bpm" : "—"}</span>
              <ChevronRight />
            </button>
            {selected === key && (
              <div className="detail">
                {w.source} · {dateOf(w)} · {num(w.minutes)} 分钟 ·{" "}
                {w.kcal ? num(w.kcal) + " kcal" : "无能量记录"} · 平均心率{" "}
                {num(w.bpm)} bpm{" "}
                {w.km && w.sport.includes("跑")
                  ? " · 配速 " +
                    Math.floor(Math.round((w.minutes * 60) / w.km) / 60) +
                    "′" +
                    String(Math.round((w.minutes * 60) / w.km) % 60).padStart(
                      2,
                      "0",
                    ) +
                    "″/km"
                  : ""}
                <TrainingDetail start={w.start} />{" "}
              </div>
            )}
          </Fragment>
        );
      })}
      {!shown.length && <p>暂无训练记录</p>}
      {!mini && shown.length > limit && (
        <button className="link" onClick={() => set(limit + 30)}>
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
type Exchange = {
  at: string;
  question: string;
  answer: string;
  calculations: {code:string; result:unknown}[];
};
function Assistant({visible,d,day,draft,edit,panel,setPanel}: {
  panel:string;setPanel:(p:string)=>void;
  visible:boolean; d:Data; day:string; draft:string; edit:(text:string)=>void
}) {
  const [memory,setMemory]=useState<{memories:string[];digest:string;covered:number}>({memories:[],digest:"",covered:0}),
    [lab,setLab]=useState<Lab|null>(null),
    [tools,setTools]=useState<Record<string,Monitor>>({}),
    [history, save] = useState<Exchange[]>([]),
    [ready, loaded] = useState(false),
    [pending, setPending] = useState(false),
    [busy, wait] = useState(false),
    [error, fail] = useState(""),
    [offline, setOffline] = useState(false);
  const field = useRef<HTMLTextAreaElement>(null);
  const log = useRef<HTMLDivElement>(null);
  const follow = useRef(true);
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
        save(old=>old.length===data.history.length?old:data.history);
        setMemory({memories:data.memories,digest:data.digest,covered:data.covered});
        const monitors=await fetch("/api/monitors",{headers:{"X-OneHealth":"1"},signal:abort.signal});
        if(monitors.ok)setTools(await monitors.json());
        const research=await fetch("/api/research",{headers:{"X-OneHealth":"1"},signal:abort.signal});
        if(research.ok)setLab(await research.json());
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
  },[visible,busy]);
  useEffect(()=>{
    if(visible)follow.current=true;
  },[visible]);
  useEffect(()=>{
    if(visible&&follow.current&&log.current)log.current.scrollTop=log.current.scrollHeight;
  },[visible,busy,pending,history]);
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
  const send=async()=>{
    if (!ready||busy||pending||offline||!d.assistant||!draft.trim())return;
    follow.current=true;
    wait(true);fail("");setPanel("");
    try {
      const res=await fetch("/api/assistant",{
        method:"POST",headers:{"X-OneHealth":"1","Content-Type":"application/json"},
        body:JSON.stringify({question:draft.trim(),revision:history.length,selected:day})
      });
      if(!res.ok)throw Error(res.status===400?"请检查输入，不要发送密码、密钥或超长内容。":res.status===409?"对话已在其他设备更新，请确认后再发送。":
        res.status===429?"助理正在回答上一条问题。":
        res.status===507?"未能保存本次对话，请检查服务器存储空间。":"发送失败，请检查服务端密钥、余额及网络。");
      const data=await res.json();
      save(data.history);edit("");
    }catch(e){fail(e instanceof Error?e.message:"连接失败，请重试。")}
    finally{wait(false)}
  };
  if(!visible)return null;
  return <div className="chat">
    <div className="agent-panel">
      <div className="agent-tabs">
        <button aria-expanded={panel==="tools"} onClick={()=>setPanel(panel==="tools"?"":"tools")}><Activity/>监控 · {Object.keys(tools).length}</button>
        <button aria-expanded={panel==="memory"} onClick={()=>setPanel(panel==="memory"?"":"memory")}><Database/>记忆 · {memory.memories.length}</button>
        <button aria-expanded={panel==="lab"} onClick={()=>setPanel(panel==="lab"?"":"lab")}><Orbit/>研究</button>
        {memory.covered>0&&<small>已压缩 {memory.covered} 轮</small>}
      </div>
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
              <p>{t.active.hypothesis}</p><pre>{t.active.code}</pre>
              <div className="agent-tabs">
                {t.samples<38?<span>回测还需 {38-t.samples} 个有效日期</span>:t.fresh<8?<span>下一轮还需 {8-t.fresh} 个新观测</span>:<button onClick={()=>{edit("请用 research 参数改进 "+key+" 预测，先查看当前版本并提出假设，再回测并解释结果。");field.current?.focus()}}>请助理研究</button>}
                {t.previous&&<button onClick={()=>updateLab({target:key,version:t.active.version})}>回退至 v{t.previous.version}</button>}
              </div>
              {t.trials.map((a,i)=><details key={i}>
                <summary>{a.date} · {a.reason}</summary>
                <p>{a.hypothesis}</p>
                {a.from&&<p>{a.from} 至 {a.to} · 平均绝对误差（{unit}）</p>}
                {([a.dev,a.test,a.live]).map((row,j)=>row&&<p key={j}>{["开发 16 条","留出 8 条","新增 8 条"][j]} · {j===2?"当前":"候选"} {row[0].toFixed(2)} · 对照 {row[1].toFixed(2)} · 基准 {row[2].toFixed(2)}</p>)}
                {a.code&&<pre>{a.code}</pre>}
              </details>)}
            </details>
          })}
          <p>两轮误差都比现用版本和基准降低 5% 以上才启用。回测不保证未来表现，预测值不作为训练目标。</p>
        </>}
      </div>}
      {panel==="memory"&&<div className="agent-info">
        <p>输入「记住：我的目标是半马」，助理会在后续回答时参考。移除记忆后不再引用此前对话，原文保留。</p>
        {memory.memories.map(m=><div key={m} className="memo"><span>{m}</span><button disabled={busy||pending} onClick={()=>{edit("忘记："+m);field.current?.focus()}}>填写移除指令</button></div>)}
        {memory.digest&&<details><summary>查看早期对话摘要</summary><div className="msg">{memory.digest}</div></details>}
      </div>}
      {panel==="tools"&&<div className="agent-info">
        <p>数据更新后自动复算。工具先通过模拟样本与历史窗口检查，失败时优先回退。验证只检查计算是否一致。</p>
        {!Object.keys(tools).length&&<button className="suggest" onClick={()=>{edit("请持续监控我近 7 天的总跑量，并与前 7 天比较。");field.current?.focus()}}>试试监控每周跑量 <ArrowUpRight/></button>}
        {Object.entries(tools).map(([key,t])=><details key={key}>
          <summary>{t.spec.days} 天 · {t.spec.metric} {operations[t.spec.op]}　{t.failed?"待修复":t.current.value==null?"样本不足":t.current.value+" "+t.current.unit}</summary>
          <p>版本 {t.version} · {new Date(t.checked).toLocaleString("zh-CN")} · {t.failed?"验证失败，暂停使用":"验证通过"}</p>
          {!t.failed&&<p>有效 {t.current.samples} 天 · 前一期 {t.prior.value??"—"} {t.current.unit}</p>}
          <pre>{t.code}</pre>
          <div className="agent-tabs">
            <button onClick={()=>{edit("请检查并改进监控工具 "+key+" 的实现，重新验证后说明变化。");field.current?.focus()}}>请助理改进</button>
            {t.previous&&<button onClick={()=>changeTool(key,"rollback")}>回退版本</button>}
            <button onClick={()=>changeTool(key,"stop")}>停止监控</button>
          </div>
        </details>)}
      </div>}
    </div>

    <div className="messages" ref={log} role="log" aria-live="polite"
      onScroll={e=>{const el=e.currentTarget;follow.current=el.scrollHeight-el.clientHeight-el.scrollTop<80}}>
      {!ready&&!offline&&<p>正在读取对话…</p>}
      {ready&&!history.length&&!busy&&!pending&&<div className="greeting">
        <div className="orb"><Orbit /></div>
        <h2>今天想了解什么？</h2>
        <p>我可以查阅你的健康和训练记录，在本机计算后回答。</p>
        {Object.keys(tools).length>0&&<div className="quick-stats">
          {Object.entries(tools).slice(0,2).map(([k,t])=><button key={k} onClick={()=>setPanel("tools")}>
            <small>{t.spec.days} 天{t.spec.metric}{operations[t.spec.op]}</small>
            <b>{t.failed?"待修复":t.current.value==null?"暂无记录":t.current.value+" "+t.current.unit}</b>
          </button>)}
        </div>}
        <div className="choices">
          {presets.map(p=><button key={p} onClick={()=>{edit(p);field.current?.focus()}}>
            {p}<ArrowUpRight/>
          </button>)}
        </div>
      </div>}
      {history.map((h,i)=><Fragment key={h.at}>
        {(i===0||local(new Date(h.at))!==local(new Date(history[i-1].at)))&&
          <small className="chat-date">{local(new Date(h.at))}</small>}
        {h.question&&<div className="msg user">{h.question}</div>}
        <div className="reply">
          <div className="author"><Orbit/>{h.question?"个人助理":"研究动态"}<small>{new Date(h.at).toLocaleTimeString("zh-CN",{hour:"2-digit",minute:"2-digit"})}</small></div>
          {h.calculations.length>0&&<details><summary>本机计算 · {h.calculations.length} 次</summary>
            {h.calculations.map((c,n)=><div key={n}><small>code_eval · {n+1}</small><pre>{c.code}</pre><small>返回给 DeepSeek 的结果</small><pre>{JSON.stringify(c.result,null,2)}</pre></div>)}
          </details>}
          <div className="msg assistant">{h.answer}</div>
        </div>
      </Fragment>)}
      {busy&&<div className="msg user">{draft}</div>}
      {(pending||busy)&&<div className="thinking"><Orbit/>正在分析…</div>}
    </div>
    <div className="composer">
      {!d.assistant&&<p className="warning">请在服务端 .env 设置 DEEPSEEK_API_KEY 并重启。</p>}
      {offline&&<p role="alert">暂时无法读取对话，正在重连…</p>}
      {error&&<p role="alert">{error}</p>}
      <div className="input-wrap">
        <textarea ref={field} aria-label="输入问题" maxLength={2000} disabled={busy} value={busy?"":draft}
          onChange={e=>edit(e.target.value)}
          onKeyDown={e=>{
            if(e.key==="Enter"&&!e.shiftKey&&!e.nativeEvent.isComposing&&e.keyCode!==229){
              e.preventDefault();send();
            }
          }} placeholder="问问睡眠、恢复，或最近一次跑步…"/>
        <div className="input-actions">
          <span><Orbit/> DeepSeek Flash</span>
          <button className="send-chat" aria-label="发送给 DeepSeek" title="发送 · Shift + Enter 换行" disabled={!ready||busy||pending||offline||!d.assistant||!draft.trim()} onClick={send}><Send/></button>
        </div>
      </div>
      <p>DeepSeek 接收问题、记忆、部分历史与按需查询的健康结果。对话保存在服务器。</p>
    </div>
  </div>
}
const paths = ["/", "/metrics", "/workouts", "/assistant", "/data"];
const panels: Record<string,string> = {
  tools: "/assistant/monitors",
  memory: "/assistant/memory",
  lab: "/assistant/research",
};

function readRoute() {
  const path = location.pathname.replace(/\/+$/, "") || "/";
  const panel = Object.keys(panels).find(k => panels[k] === path) || "";
  const page = panel || (path === "/" && location.hash === "#assistant")
    ? 3 : Math.max(0, paths.indexOf(path));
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
  const path = r.page === 3 && r.panel ? panels[r.panel] : paths[r.page];
  return path + (q.size ? "?" + q.toString() : "");
}
function useRoute() {
  const [route, update] = useState(readRoute);
  useEffect(()=>{
    function sync() {
      const next = readRoute(), url = routeUrl(next);
      if (url !== location.pathname+location.search+location.hash)
        history.replaceState(null,"",url);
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
    document.title = nav[route.page]+" · OneHealth";
    if (!route.selected) window.scrollTo(0,0);
  },[route.page]);
  function navigate(changes:Partial<Route>) {
    const url = routeUrl({...route,...changes});
    if (url === location.pathname+location.search) return;
    history.pushState(null,"",url);
    update(readRoute());
  }
  return {route,navigate};
}

function App() {
  const {route,navigate}=useRoute();
  const {page,day,metric,span,panel}=route;
  const destination=(next:number)=>next===page?route:{...route,page:next,panel:"",selected:""};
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
  const items = d?.workouts.filter((w) => dateOf(w) <= day) ?? [];
  return (
    <>
      <aside>
        <div className="brand">
          <Logo />
          OneHealth
        </div>
        <nav>
          {nav.map((n, i) => {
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
                {n}
              </a>
            );
          })}
        </nav>
        <div className="privacy">
          <ShieldCheck />
          <div>
            {d?.mtls ? "证书已验证" : "HTTP 连接"}
            <small>个人健康资料库</small>
          </div>
        </div>
      </aside>
      <main className={page===3?"chat-page":""}>
        <header>
          <h1>{nav[page]}</h1>
          {page !== 4 && (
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
          )}
          <button
            className="refresh"
            onClick={refresh}
            aria-label="刷新"
            disabled={busy}
          >
            <RefreshCw />
          </button>
        </header>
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
            {page === 2 && (
              <Running items={items} day={day} loads={d.loads?.[day]} />
            )}
            {(page === 0 || page === 1) && d.insights && (
              <Insights v={d.insights} day={day} />
            )}
            {(page === 0 || page === 2) && (
              <Workouts
                key={page}
                route={route} navigate={navigate}
                items={items}
                mini={page === 0}
                more={() => go(2)}
              />
            )}
            <Assistant panel={panel} setPanel={panel=>navigate({panel})} visible={page===3} {...{ d, day, draft, edit }} />
            {page === 4 && (
              <>
                <Center units={Object.keys(d.units)} refresh={refresh} />
                <section className="settings">
                  <h2>
                    <LockKeyhole /> 连接与隐私
                  </h2>
                  <p>
                    {d.mtls
                      ? "双向 TLS · 已通过客户端证书认证"
                      : "HTTP · 未启用身份认证，请仅在受信任的网络中使用。"}
                  </p>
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
                    仅在提问时调用。对话及计算结果保存在服务器，同一资料库共用一条对话。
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
function Running({
  items,
  day,
  loads,
}: {
  items: Workout[];
  day: string;
  loads?: Row;
}) {
  const runs = items.filter((w) => w.sport.includes("跑") && w.km && w.km > 0);
  const weeks = Array.from({ length: 8 }, (_, i) => {
    const end = add(day, (i - 7) * 7),
      start = add(end, -6);
    const list = runs.filter((w) => dateOf(w) >= start && dateOf(w) <= end);
    const km = list.reduce((a, w) => a + w.km!, 0),
      time = list.reduce((a, w) => a + w.minutes, 0);
    return { start, end, km, time, count: list.length };
  });
  const peak = Math.max(...weeks.map((x) => x.km), 1),
    latest = weeks[7];
  if (!runs.length && !loads) return null;
  return (
    <section>
      <div className="row">
        <h2>
          <Footprints />
          跑量趋势
        </h2>
        <small>近 8 周 · 每 7 天</small>
      </div>
      <div className="extras">
        <b>近 7 天　{num(latest.km)} km</b>
        <span>
          {latest.count} 次 · {num(latest.time)} 分钟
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
            <span>{num(w.km)}</span>
            <i
              style={{
                height: (84 * w.km) / peak + 2,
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
