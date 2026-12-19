import {Track} from "./Track.js";
import { useState, useEffect, useRef } from "./react.js";
import { Activity, Download, Upload, Watch, Network, Footprints } from "./icons.js";
const fineAccess = [
  ["heartRate","Apple Watch 原始心率"],
  ["sleep","睡眠阶段与时间"],
  ["loads","高驰训练负荷"],
  ["samples","训练分圈及逐点数据"],
  ["gps","GPS 相对轨迹"],
] as const;
type Scope = Partial<Record<typeof fineAccess[number][0],boolean>> & { days: number; metrics: string[]; workouts: boolean };
type Issue = {
  id: string;
  start?: number;
  weekEnd?: string;
  sport?: string;
  items: string[];
  reason: string;
};
type Status = {
  paired: boolean;
  bridgePaired: boolean;
  bridgePhase?: "scan"|"claimed"|"expired";
  bridgePending: boolean;
  bridgeLast?: string;
  applePhase?: "scan" | "claimed" | "expired";
  appleEvent?: string;
  appleNext?: { at:number; historyPending:boolean };
  appleForce?: boolean;
  local: boolean;
  address: string;
  daily: string;
  history: string;
  busy: boolean;
  stage: string;
  syncing: boolean;
  auto: boolean;
  coros: string;
  mcpIp?: string;
  scope?: Scope;
  progress?: {
    total: number;
    done: number;
    pending: Issue[];
    archived: Issue[];
  };
};
const headers = { "X-OneHealth": "1" };
const errors: Record<number, string> = {
  409: "已有任务运行，请稍后重试",
  413: "文件超过上传限制",
  422: "未能解析有效记录，请检查来源和格式",
  502: "连接高驰失败，请检查网络和授权",
};
const reason: Record<string, string> = {
  generating: "高驰尚未生成",
  gateway: "服务暂不可用",
  range: "超出查询范围",
  empty: "未返回数据",
};
const empty: Scope = { days: 30, metrics: [], workouts: false };
type Feedback = { text:string; error:boolean };
const completed:Record<string,string>={
  "apple-now":"已解除间隔限制，请在解锁的 iPhone 上运行 OneHealth Web",
  "bridge-revoke":"已撤销 Bridge 的上传权限",rebuild:"健康指标已重新计算",pair:"上传令牌已生成",revoke:"已撤销 iPhone 配对",
  "login-finish":"已连接高驰",pause:"已归档该记录",restore:"已恢复重试",
  scope:"已保存共享范围",auto:"已开启高驰自动同步"
};
const working:Record<string,string>={
  sync:"正在同步高驰训练",history:"正在回填历史训练",archive:"正在补齐训练明细",
  retry:"正在重试高驰查询",pause:"正在归档",restore:"正在恢复重试",
  "login-start":"正在获取授权链接","login-finish":"正在验证高驰授权"
};
function Notice({message,close}:{message:Feedback;close:()=>void}){
  const [paused,pause]=useState(false);
  useEffect(()=>{
    const dismiss=(e:KeyboardEvent)=>{if(e.key==="Escape")close()};
    window.addEventListener("keydown",dismiss);
    const timeout=message.error||paused?undefined:window.setTimeout(close,3000);
    return ()=>{clearTimeout(timeout);window.removeEventListener("keydown",dismiss)};
  },[message,paused]);
  return <div className={"notice"+(message.error?" notice-error":"")}
    onMouseEnter={()=>pause(true)} onMouseLeave={()=>pause(false)}
    onFocus={()=>pause(true)} onBlur={()=>pause(false)}>
    <svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true">
      <circle cx="10" cy="10" r="9" fill="currentColor"/>
      <path d={message.error?"M10 5.5v5M10 14v.1":"m5.8 10 2.8 2.8 5.6-5.6"} fill="none" stroke="#173633" strokeWidth="1.9" strokeLinecap="round" strokeLinejoin="round"/>
    </svg>
    <span role={message.error?"alert":"status"}>{message.text}</span>
    <button onClick={close} aria-label="关闭提示"><svg width="16" height="16" viewBox="0 0 16 16" aria-hidden="true"><path d="m4 4 8 8M12 4l-8 8" fill="none" stroke="currentColor" strokeWidth="1.6" strokeLinecap="round"/></svg></button>
  </div>
}
export function Center({
  units,
  refresh,
}: {
  units: string[];
  refresh: () => Promise<void>;
}) {
  const scanBox=useRef<HTMLDivElement>(null);
  const [s, set] = useState<Status>(),
    [scope, edit] = useState(empty),
    [qr,setQr]=useState<{path:string;size:number;until:number}|null>(null),
    [left,setLeft]=useState(0),
    [key, show] = useState(""),
    [login, link] = useState(""),
    [msg, say] = useState<Feedback|null>(null),
    [offline,setOffline]=useState(false),
    [task, wait] = useState(""),
    [percent, progress] = useState(0);
  useEffect(() => {
    let closed = false,
      first = true,
      timer: number;
    async function poll() {
      try {
        const res = await fetch("/api/status", { headers });
        if (!res.ok) throw Error();
        const data: Status = await res.json();
        if (closed) return;
        setOffline(false);
        set(data);
        if(!task)setQr(prev=>prev&&(prev.bridge?data.bridgePhase:data.applePhase)==="scan"?prev:null);
        if (first) {
          edit(data.scope || empty);
          first = false;
        }
      } catch {
        if (!closed) setOffline(true);
      }
      if (!closed) timer = window.setTimeout(poll, task ? 850 : 4000);
    }
    poll();
    return () => {
      closed = true;
      clearTimeout(timer);
    };
  }, [task]);
  useEffect(()=>{
    if(!qr)return;
    scanBox.current?.scrollIntoView({block:"center"});
    const timer=window.setInterval(()=>{
      const remain=Math.ceil((qr.until-Date.now())/1000);
      setLeft(remain);
      if(remain<=0)setQr(null);
    },1000);
    return ()=>clearInterval(timer);
  },[qr]);
  async function act(name: string, data: unknown = {}) {
    if (
      (name === "pair"||name==="qr") &&
      s?.paired &&
      !confirm(name==="qr"?"新指令首次连接成功后，旧指令将失效。继续配对吗？":"重置后，原快捷指令需要更换令牌。继续吗？")
    )
      return;
    if(name==="bridge-qr"&&s?.bridgePaired&&!confirm("新设备连接成功后，原 Bridge 将失效。继续吗？"))return;
    if(name==="bridge-revoke"&&!confirm("停止 Bridge 上传？已保存的数据和快捷指令配对将保留。"))return;
    wait(name);
    say(null);
    try {
      const res = await fetch("/api/control/" + name, {
        method: "POST",
        headers: { ...headers, "Content-Type": "application/json" },
        body: JSON.stringify(data),
      });
      if (!res.ok)
        throw Error(errors[res.status] || "操作失败，请检查服务和配置");
      const v = await res.json();
      if(name==="qr"||name==="bridge-qr"){show("");setLeft(300);setQr({url:v.url,bridge:name==="bridge-qr",path:v.qr,size:v.size,until:Date.now()+300000});}
      if(name==="pair"||name==="revoke"||name==="bridge-revoke")setQr(null);
      if (v.key) show(v.key);
      if (name === "revoke") show("");
      if (v.url && name!=="qr" && name!=="bridge-qr") link(v.url);
      if (name === "login-finish") link("");
      const text=name==="auto"&&!(data as {enabled:boolean}).enabled?"已关闭高驰自动同步":
        name==="scope"&&data===null?"已停止 MCP 数据共享":completed[name];
      if(text)say({text,error:false});
      await refresh();
    } catch (e) {
      say({text:e instanceof Error?e.message:"操作失败，请稍后重试",error:true});
    } finally {
      wait("");
    }
  }
  function upload(file: File) {
    const ext = file.name.split(".").pop()?.toLowerCase();
    if (!ext || !["zip", "xml", "tcx", "json"].includes(ext)) {
      say({text:"请选择 ZIP、XML、JSON 或 TCX 文件",error:true});
      return;
    }
    const xhr = new XMLHttpRequest();
    progress(0);
    wait("upload");
    say(null);
    xhr.open("POST", "/api/import/" + ext);
    xhr.setRequestHeader("X-OneHealth", "1");
    xhr.upload.onprogress = (e) =>
      e.lengthComputable && progress(Math.round((100 * e.loaded) / e.total));
    xhr.onloadend = () => {
      wait("");
      if (xhr.status === 200) {
        say({text:"导入完成，已跳过重复文件",error:false});
        refresh();
      } else say({text:errors[xhr.status] || "导入未完成，请检查文件及服务状态",error:true});
    };
    xhr.send(file);
  }
  if (!s) return <p>{offline?"连接中断，正在重试…":"读取同步状态…"}</p>;
  const p = s.progress,
    locked = !!task || s.busy;
  return (
    <>
      {msg&&<Notice message={msg} close={()=>say(null)}/>}
      {offline&&<p role="status">连接中断，正在重试…</p>}
      <div className="hub">
        <section className="bridge-panel">
          <h2><Activity/>OneHealth Bridge</h2>
          <p>通过 iPhone 同步 Apple Watch 数据。配对后在 App 授予读取权限，锁屏期间未读取的记录会在下次运行时补传。</p>
          <div className="sync-guide" role="status">
            <strong>{s.bridgePhase==="scan"?"等待 Bridge 扫码":s.bridgePhase==="claimed"?"已领取，等待设备连接":s.bridgePaired?"iPhone 已连接":"尚未连接 Bridge"}</strong>
            <span>{s.bridgePending?"已接收分批数据，等待本次同步完成":s.bridgeLast?"最近完成同步　"+s.bridgeLast:"与快捷指令分别授权，可独立撤销。"}</span>
          </div>
          {s.local?<p>请先配置手机能访问的 OH_UPLOAD_URL。</p>:<div>
            <button className="pick" disabled={locked} onClick={()=>act("bridge-qr")}>{qr?.bridge?"刷新二维码":s.bridgePaired?"重新配对 Bridge":"配对 Bridge"}</button>
            {qr?.bridge&&<button onClick={()=>setQr(null)}>隐藏</button>}
            {(s.bridgePaired||s.bridgePhase==="claimed"||s.bridgePhase==="scan")&&<button disabled={locked} onClick={()=>act("bridge-revoke")}>撤销配对</button>}
          </div>}
          {qr?.bridge&&<div ref={scanBox} className="pair-box">
            <svg style={{width:qr.size*Math.floor(268/qr.size),maxWidth:"100%"}} role="img" aria-label="Bridge 配对二维码" viewBox={"0 0 "+qr.size+" "+qr.size} shapeRendering="crispEdges"><path d={qr.path} fill="#000"/></svg>
            <strong>用 Bridge 扫码 · {Math.floor(left/60)}:{String(left%60).padStart(2,"0")}</strong>
            <button onClick={async()=>{try{await navigator.clipboard.writeText(qr.url);say({text:"已复制一次性配对链接，请在 Bridge 中粘贴",error:false})}catch{say({text:"浏览器无法复制，请直接扫描二维码",error:true})}}}>复制配对链接</button>
            <small>打开 iPhone 上的 OneHealth Bridge，选择「扫描配对码」。请核对服务器地址，勿分享二维码。</small>
          </div>}
        </section>
        <section>
          <h2>
            <Upload />
            导入历史数据
          </h2>
          <p>
            首次使用建议导入 Apple 健康完整导出包。也可导入健康 XML、OneHealth
            JSON 和 TCX 训练文件。
          </p>
          <label className="pick">
            选择文件
            <input
              type="file"
              disabled={locked}
              accept=".zip,.xml,.tcx,.json"
              onChange={(e) => {
                const f = e.target.files?.[0];
                if (f) upload(f);
                e.target.value = "";
              }}
            />
          </label>
          {(task==="upload"||task==="rebuild"||(!task&&s.busy&&!s.syncing))&&(
            <div className="import-progress" role="status">
              <span>{task==="upload"&&percent<100?"正在上传 · "+percent+"%":task==="rebuild"?"正在重新计算指标":s.busy&&s.stage?s.stage:"正在处理健康数据"}</span>
              <progress aria-label="导入进度" max="100" value={task==="upload"&&percent<100?percent:undefined}/>
            </div>
          )}
          <p>
            iPhone 健康 → 头像 → 导出所有健康数据。ZIP
            无需解压，上传后保存在服务器。
          </p>
          <button disabled={locked} onClick={() => act("rebuild")}>
            重新计算指标
          </button>
        </section>
        <section>
          <h2>
            <Watch />
            iPhone 快捷指令
          </h2>
          <p>
            日常同步　{s.daily === "new" ? "等待首次上传" : s.daily}
            <br />
            历史回填　
            {s.history === "new"
              ? "尚未开始"
              : s.history === "done"
                ? "已完成"
                : s.history}
          </p>
          <div className="sync-guide" role="status">
            <strong>{s.applePhase==="scan"?"等待扫码领取":s.applePhase==="claimed"?"已领取 · 请在 15 分钟内运行指令":s.applePhase==="expired"?"本次配对已过期，请重新扫码":s.paired?"上传令牌已启用":"尚未配对"}</strong>
            {s.appleEvent?<span>{s.appleEvent}</span>:s.applePhase==="claimed"?<span>还没收到连接请求。确认已粘贴整段配置，解锁运行 OneHealth Web，并允许访问服务器。</span>:null}
          </div>
          {s.local?<p>扫码配对需要手机可访问的上传地址。请设置 OH_BIND 为服务器的 VPN 地址，或单独配置 OH_UPLOAD_BIND / OH_UPLOAD_URL。</p>:<>
            <div><button className="pick scan" disabled={locked} onClick={()=>act("qr")}>
              <svg width="17" height="17" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true"><path d="M1 1h5v5H1zM10 1h5v5h-5zM1 10h5v5H1zM10 9v3h3v3M15 9v2M9 15h2"/></svg>
              {qr&&!qr.bridge?"刷新二维码":"扫码配对 iPhone"}</button>
              {qr&&!qr.bridge&&<button onClick={()=>setQr(null)}>隐藏</button>}
            </div>
            {qr&&!qr.bridge&&<div ref={scanBox} className="pair-box">
              <svg style={{width:qr.size*Math.floor(268/qr.size),maxWidth:"100%"}} role="img" aria-label="iPhone 配对二维码" viewBox={"0 0 "+qr.size+" "+qr.size} shapeRendering="crispEdges"><path d={qr.path} fill="#000"/></svg>
              <strong>用 iPhone 相机扫码 · {Math.floor(left/60)}:{String(left%60).padStart(2,"0")}</strong>
              <small>领取后复制整段配置，下载指令并粘贴一次。请勿分享二维码，重新生成会使上一份待配对配置失效。</small>
            </div>}
            <small>{s.address}</small>
          </>}
          <div className="sync-guide">
            <strong>智能同步 · 锁屏时跳过</strong>
            {s.paired&&<div className="apple-window">
              <span>{s.appleForce?"请在解锁的 iPhone 上运行指令，本次不受间隔限制。":
                s.appleNext?"下次日常检查最早于 "+new Date(s.appleNext.at*1000).toLocaleString("zh-CN",{month:"numeric",day:"numeric",hour:"2-digit",minute:"2-digit",hour12:false})+"，需由 iPhone 触发。":"等待 iPhone 触发下一次同步。"}</span>
              {s.appleNext&&!s.appleForce&&<button disabled={locked} onClick={()=>act("apple-now")}>跳过本次等待</button>}
              {s.appleForce&&/iPhone|iPad/i.test(navigator.userAgent)&&<a href="shortcuts://run-shortcut?name=OneHealth%20Web">运行快捷指令</a>}
            </div>}
            {s.paired&&s.appleNext?.historyPending&&<span>还有一批历史记录待补传，等待期间可单独重试。</span>}
            <span>请安装智能同步版。日常检查成功后，2 小时内跳过重复读取。解锁本身不会触发补传。</span>
            <span>在「快捷指令 → 自动化 → ＋ → App」选择常用 App，勾选「打开时」，选择「立即运行」和 OneHealth Web。</span>
            <details><summary>更新旧指令与保留定时同步</summary>
              <p>已有旧版请重新扫码，下载后选「替换」，粘贴新配置。解锁并保持亮屏运行一次，确认上方接收状态。数据相同时不会重复上传，日常同步时间保持不变。</p>
              <p>可保留「特定时间」自动化，确认选中新版指令。手机需能访问服务器。</p>
              <div className="sync-times">{["08:00","12:00","18:00","23:00"].map(t=><b key={t}>{t}</b>)}</div>
            </details>
          </div>
          <details><summary>手动安装与令牌管理</summary>
            <div className="extras">
            <a className="pick" href="/OneHealth.shortcut" download><Download/>下载智能同步版</a>
            <button disabled={locked} onClick={()=>act("pair")}>{s.paired?"重置令牌":"生成上传令牌"}</button>
            <button disabled={locked} onClick={()=>act("revoke")}>撤销配对</button>
            </div>
            {key&&<div className="secret">复制整段配置后隐藏。<code>{s.address+"|"+key}</code>
              <button onClick={()=>show("")}>隐藏</button></div>}
          </details>
          <details>
            <summary>安装、授权与增量回填</summary>
            <p>
              在 iPhone 打开下载的指令，按提示粘贴整段配置。未出现提示时编辑第一个文本。只在可信加密网络或
              HTTPS 上使用，不要分享已填令牌的指令。
            </p>
            <p>
              解锁后运行一次并授权。若提示健康项目过多，在设置 → App → 快捷指令
              → 高级中允许共享大量数据。已有自动化请确认运行的是新版 OneHealth Web。
            </p>
            <p>
              每天首次回看 48 小时，当天再次运行重叠 30 分钟。每轮另回填 15
              天的睡眠、静息心率、HRV、最大摄氧量、体重和体脂率。长时间中断请补导完整
              ZIP。
            </p>
          </details>
        </section>
        <section>
          <h2>
            <Footprints />
            高驰训练
          </h2>
          <label>
            <input
              type="checkbox"
              disabled={locked}
              checked={s.auto}
              onChange={(e) => act("auto", { enabled: e.target.checked })}
            />
            每 6 小时同步，分批补齐明细
          </label>
          <div>
            {[
              ["sync", "立即同步"],
              ["history", "回填历史"],
              ["archive", "补齐明细"],
              ["retry", "重试"],
              ["login-start", "登录高驰"],
            ].map(([id, title]) => (
              <button
                key={id}
                disabled={locked || s.syncing}
                onClick={() => act(id)}
              >
                {title}
              </button>
            ))}
          </div>
          {login && (
            <div>
              <a href={login} target="_blank" rel="noreferrer">
                前往高驰授权
              </a>
              <button disabled={locked} onClick={() => act("login-finish")}>
                已完成授权
              </button>
            </div>
          )}
          {(working[task]||s.syncing||s.coros)&&<p role="status">{working[task]?working[task]+"…":s.syncing?"正在同步高驰训练…":s.coros}</p>}
          {p && (
            <>
              <progress max={p.total || 1} value={p.done} />
              <p>
                训练详情与分圈　{p.done} / {p.total}
              </p>
              {(["pending", "archived"] as const).map((k) =>
                p[k]?.map((i) => (
                  <div key={i.id}>
                    <span>
                      {k === "pending" ? "待重试" : "已归档"} ·{" "}
                      {i.start
                        ? new Date(i.start * 1000).toLocaleDateString()
                        : i.weekEnd}{" "}
                      {i.sport} ·{" "}
                      {i.items
                        .map((t) =>
                          t === "details"
                            ? "训练详情"
                            : t === "laps"
                              ? "分圈"
                              : t,
                        )
                        .join(" / ")}{" "}
                      · {reason[i.reason] || i.reason}
                    </span>
                    <button
                      disabled={locked || s.syncing}
                      onClick={() =>
                        act(k === "pending" ? "pause" : "restore", { id: i.id })
                      }
                    >
                      {k === "pending" ? "手动归档" : "恢复重试"}
                    </button>
                  </div>
                )),
              )}
            </>
          )}
        </section>
        <section>
          <h2>
            <Network />
            MCP 数据共享
          </h2>
          <p>
            {s.scope
              ? "已授权近 " +
                s.scope.days +
                " 天 · " +
                s.scope.metrics.length +
                " 项指标" +
                (s.scope.workouts ? "及训练" : "") + fineAccess.filter(([k])=>s.scope?.[k]).map(([,label])=>" · "+label).join("")
              : "未共享"}
            <br />
            {s.mcpIp
              ? "http://" + s.mcpIp + ":8765/mcp"
              : "HTTP 监听未配置，可用本机 stdio"}
          </p>
          <label>
            最近{" "}
            <input
              type="number"
              min={1}
              max={366}
              value={scope.days || ""}
              onChange={(e) => edit({ ...scope, days: +e.target.value })}
            />{" "}
            天
          </label>
          <label>
            <input
              type="checkbox"
              checked={scope.workouts}
              onChange={(e) => edit({ ...scope, workouts: e.target.checked, ...(!e.target.checked?{samples:false,gps:false}:{}) })}
            />
            训练摘要
          </label>
          <fieldset className="detail-access">
            <legend>明细授权</legend>
            {fineAccess.map(([key,title])=><label key={key}>
              <input type="checkbox" checked={!!scope[key]}
                disabled={key==="samples"?!scope.workouts:key==="gps"?!scope.samples:false}
                onChange={e=>edit({...scope,[key]:e.target.checked,...(key==="samples"&&!e.target.checked?{gps:false}:{})})}/>
              {title}
            </label>)}
            <small>开启训练摘要后可共享分圈及已缓存的 FIT 数据。轨迹需额外勾选，形状可能暴露运动地点。</small>
          </fieldset>
          <details>
            <summary>选择指标（{scope.metrics.length}）</summary>
            <div className="catalog">
              {units.sort().map((m) => (
                <label key={m}>
                  <input
                    type="checkbox"
                    checked={scope.metrics.includes(m)}
                    onChange={(e) =>
                      edit({
                        ...scope,
                        metrics: e.target.checked
                          ? [...scope.metrics, m]
                          : scope.metrics.filter((x) => x !== m),
                      })
                    }
                  />
                  {m}
                </label>
              ))}
            </div>
          </details>
          <div>
            <button
              disabled={
                locked ||
                !Number.isInteger(scope.days) ||
                scope.days < 1 ||
                scope.days > 366 ||
                (!scope.metrics.length && !scope.workouts && !fineAccess.some(([k])=>scope[k]))
              }
              onClick={() => act("scope", scope)}
            >
              {task==="scope"?"正在更新共享范围…":"保存共享范围"}
            </button>
            {s.scope && (
              <button disabled={locked} onClick={() => act("scope", null)}>
                停止共享
              </button>
            )}
          </div>
        </section>
      </div>
    </>
  );
}
type Series = { name: string; unit: string; values: (number | undefined)[]; pace?: boolean };
export function TrainingPlot({ labels, series, title, open }: {
  labels: string[]; series: Series[]; title: string; open?: (index: number) => void;
}) {
  const [metric, choose] = useState("");
  const [cursor, focus] = useState<number>();
  const options = series.filter(s => s.values.some(n => n && n > 0));
  const current = options.find(s => s.name === metric) || options[0];
  if (!current) return null;
  const { values, unit, pace, name } = current;
  const valid = values.filter((n): n is number => n != null && n > 0);
  const peak = Math.max(...valid);
  const fastest = Math.min(...valid);
  const format = (n?: number) => !n || n <= 0 ? "—" : pace
    ? Math.floor(Math.round(n) / 60) + "′" + String(Math.round(n) % 60).padStart(2,"0") + "″"
    : n.toLocaleString("zh-CN",{maximumFractionDigits:unit==="km"?2:1});
  const selected = cursor != null && cursor < labels.length ? cursor : values.findLastIndex(n => n && n > 0);
  const color = unit==="bpm" ? "#c5524b" : pace ? "#4266c5" : "var(--green)";
  return <div className="training-plot">
    <div className="row">
      <strong>{title}</strong>
      <div className="seg">{options.map(s =>
        <button key={s.name} aria-pressed={name===s.name} className={name===s.name?"on":""}
          onClick={()=>{choose(s.name);focus(undefined)}}>{s.name}</button>)}</div>
    </div>
    <div className="row plot-readout">
      <span>{labels[selected]}　<b style={{color}}>{format(values[selected])} {values[selected] ? unit : ""}</b></span>
      {open && <button className="link" onClick={()=>open(selected)}>查看训练 ›</button>}
    </div>
    <div className="plot-scroll">
      <div className="plot-bars" style={{minWidth:open?0:labels.length*44}}>
        {values.map((n,i)=>{
          const label=labels[i];
          const height=n && n>0 ? 100*(pace?fastest/n:n/peak) : 0;
          const show=!open || i===0 || i===labels.length-1 || (i%3===0 && i<labels.length-2);
          return <button key={i} type="button" aria-label={label+" "+name+" "+format(n)+" "+unit}
            aria-pressed={selected===i} onFocus={()=>focus(i)} onClick={()=>focus(i)}
            onPointerEnter={e=>{if(e.pointerType==="mouse")focus(i)}}>
            <span><i style={{height:height+"%",background:color}}/></span>
            <small>{show?(open?label.slice(5,10).replace("-","/"):i+1):" "}</small>
          </button>
        })}
      </div>
    </div>
    <small>{pace?"柱高按速度绘制，越高越快":"柱高表示"+name+"（"+unit+"）"}{valid.length<values.length?" · 空缺为未记录":""}</small>
  </div>;
}
type Lap = {
  groundTime?: number;
  distance: number;
  time: number;
  avgHr?: number;
  avgPower?: number;
  avgCadence?: number;
};
type Exercise={exercise:string;seconds:number;sets:number;reps:number;bpm:number;max:number};
type Extra = { exercises?:Exercise[]; details?: Record<string, number | string>; laps: Lap[] };
type FitTrack = {exercises?:Exercise[];points:[number,...Array<number|null>][]; laps:Lap[]};
export function TrainingDetail({ start, source, updated, kind, sport, refresh }: { refresh:()=>void; start: string; source: string; updated: number; kind?:number; sport:string }) {
  const [extra, set] = useState<Extra | null>();
  const [failed, fail] = useState(false);
  const [track, show]=useState<FitTrack>();
  const [attempt,retry]=useState(0);
  const [error,report]=useState("");
  const run=sport.includes("跑"), cycle=sport.includes("骑");
  useEffect(()=>{
    if(kind==null)return;
    const controller=new AbortController();
    report("");
    fetch("/api/training/track",{method:"POST",headers:{...headers,"Content-Type":"application/json"},
        body:JSON.stringify({start}),signal:controller.signal})
      .then(r=>{
        if(!r.ok)throw Error(r.status===409?"高驰正在同步，稍后可重试。":r.status===422?"这次训练的 FIT 文件无法解析。":"暂时无法下载 FIT 文件，请检查高驰登录状态和下载额度。");
        return r.json();
      }).then(v=>{if(!controller.signal.aborted){show(v);if(v.recapUpdated)refresh()}})
      .catch(e=>{if(!controller.signal.aborted)report(e.message)});
    return ()=>controller.abort();
  },[start,kind,attempt]);
  useEffect(() => {
    let live = true;
    fail(false);
    fetch("/api/training", { headers })
      .then(r => { if (!r.ok) throw Error(); return r.json(); })
      .then(v => {
        if (live) set(v[start] ?? v[new Date(start).toISOString().replace(/\.\d+Z$/, "Z")] ?? null);
      })
      .catch(() => { if (live) fail(true); });
    return () => { live = false; };
  }, [start, updated]);
  const waiting=kind!=null && !track && !error;
  const missing = failed ? <p role="alert">分圈加载失败，请刷新重试。</p> : waiting || extra===undefined ? null :
    <p>{source.includes("高驰") ? "暂无距离分圈，可在数据中心的「高驰训练」中补齐明细。" : "这次训练仅有汇总记录，未导入分圈数据。"}</p>;
  const labels: Record<string, string> = {
    load: "训练负荷",
    aerobic: "有氧效果",
    anaerobic: "无氧效果",
    ascent: "爬升 m",
    descent: "下降 m",
    ratio: "垂直比 %",
    focus: "训练重点",
    cadence: cycle?"踏频 rpm":"步频 spm",
    power: "功率 W",
    stride: "步幅 m",
    contact: "触地 ms",
    oscillation: "垂直振幅 cm",
    bestKm: "最快公里",
  };
  const focus:Record<string,string>={Recovery:"恢复",Base:"基础耐力",Tempo:"节奏",Threshold:"阈值",Speed:"速度",Endurance:"耐力",Anaerobic:"无氧",Aerobic:"有氧"};
  const exercises=extra?.exercises?.length?extra.exercises:track?.exercises;
  const rows = (extra?.laps?.length ? extra.laps : track?.laps || [])
    .filter((l) => l.distance > 0 && l.time > 0)
    .map((l) => ({ ...l, pace: Math.round((l.time * 100000) / l.distance) }));
  const best = Math.min(...rows.map((l) => l.pace));
  return (
    <>
      {track && <Track points={track.points} run={run} cycle={cycle}/>}
      {waiting && <p role="status">正在从高驰读取本次训练的 FIT 数据…</p>}
      {error && <div className="row"><p role="alert">{error}</p><button className="link" onClick={()=>retry(attempt+1)}>重试</button></div>}
      {extra?.details && Object.keys(extra.details).length>0 && <dl className="training-facts">
        {Object.entries(extra.details).map(([k,v]) => {
          const [label,unit]= (labels[k]||k).split(" ");
          return <div key={k}><dt>{label}</dt><dd>{k==="focus"?focus[v]||v:v} <small>{unit}</small></dd></div>
        })}
      </dl>}
      {exercises?.length ? <div className="splits exercises">
        <table><thead><tr>{["动作","组数","次数","时长","平均心率","最高心率"].map(h=><th key={h}>{h}</th>)}</tr></thead>
          <tbody>{exercises.map((e,i)=><tr key={i}><td>{e.exercise==="Whole Body"?"全身":e.exercise}</td>
            <td>{e.sets||"—"}</td><td>{e.reps||"—"}</td><td>{e.seconds?Math.round(e.seconds)+" 秒":"—"}</td>
            <td>{e.bpm||"—"}</td><td>{e.max||"—"}</td></tr>)}</tbody>
        </table>
      </div> : rows.length ? <TrainingPlot title="分圈对比" labels={rows.map((l,i)=> "第 "+(i+1)+" 圈 · "+(l.distance/100000).toFixed(2)+" km")}
        series={[
          cycle?{name:"速度",unit:"km/h",values:rows.map(l=>36*l.distance/1000/l.time)}:{name:"配速",unit:"/km",pace:true,values:rows.map(l=>l.pace)},
          {name:"心率",unit:"bpm",values:rows.map(l=>l.avgHr)},
          {name:cycle?"踏频":"步频",unit:cycle?"rpm":"spm",values:rows.map(l=>l.avgCadence)},
          {name:"功率",unit:"W",values:rows.map(l=>l.avgPower)},
          {name:"触地时间",unit:"ms",values:rows.map(l=>l.groundTime)},
        ]}/> : missing}
      {!exercises?.length && !!rows.length && (
        <div className="splits">
          <table>
            <thead>
              <tr>
                {[
                  "分圈",
                  "距离 km",
                  cycle?"速度 km/h":"配速 /km",
                  "心率 bpm",
                  cycle?"踏频 rpm":"步频 spm",
                  "功率 W",
                ].map((x) => (
                  <th key={x}>{x}</th>
                ))}
              </tr>
            </thead>
            <tbody>
              {rows.map((l, i) => (
                <tr key={i}>
                  <td>{i + 1}</td>
                  <td>{(l.distance / 100000).toFixed(2)}</td>
                  <td
                    style={{
                      background:
                        "linear-gradient(to right,#c3e9de " +
                        (best / l.pace) * 100 +
                        "%, transparent 0)",
                    }}
                  >
                    {cycle?(0.036*l.distance/l.time).toFixed(1):<>{Math.floor(l.pace / 60)}′
                    {String(l.pace % 60).padStart(2, "0")}″</>}
                  </td>
                  <td>{l.avgHr || "—"}</td>
                  <td>{l.avgCadence || "—"}</td>
                  <td>{l.avgPower || "—"}</td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </>
  );
}
