import { useState, useEffect, useRef } from "./react.js";
import { Download, Upload, Watch, Network, Footprints } from "./icons.js";
type Scope = { days: number; metrics: string[]; workouts: boolean };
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
    [msg, say] = useState(""),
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
        set(data);
        if (first) {
          edit(data.scope || empty);
          first = false;
        }
      } catch {
        if (!closed) say("无法连接数据服务");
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
    wait(name);
    say("");
    try {
      const res = await fetch("/api/control/" + name, {
        method: "POST",
        headers: { ...headers, "Content-Type": "application/json" },
        body: JSON.stringify(data),
      });
      if (!res.ok)
        throw Error(errors[res.status] || "操作失败，请检查服务和配置");
      const v = await res.json();
      if(name==="qr"){show("");setLeft(300);setQr({path:v.qr,size:v.size,until:Date.now()+300000});}
      if(name==="pair"||name==="revoke")setQr(null);
      if (v.key) show(v.key);
      if (name === "revoke") show("");
      if (v.url && name!=="qr") link(v.url);
      if (name === "login-finish") link("");
      say("已完成");
      await refresh();
    } catch (e) {
      say(String(e));
    } finally {
      wait("");
    }
  }
  function upload(file: File) {
    const ext = file.name.split(".").pop()?.toLowerCase();
    if (!ext || !["zip", "xml", "tcx", "json"].includes(ext)) {
      say("请选择 ZIP、XML、JSON 或 TCX 文件");
      return;
    }
    const xhr = new XMLHttpRequest();
    progress(0);
    wait("upload");
    say("");
    xhr.open("POST", "/api/import/" + ext);
    xhr.setRequestHeader("X-OneHealth", "1");
    xhr.upload.onprogress = (e) =>
      progress(Math.round((100 * e.loaded) / e.total));
    xhr.onloadend = () => {
      wait("");
      if (xhr.status === 200) {
        say("导入完成，重复文件已自动跳过");
        refresh();
      } else say(errors[xhr.status] || "导入未完成，请检查文件及服务状态");
    };
    xhr.send(file);
  }
  if (!s) return <p>{msg || "读取同步状态…"}</p>;
  const p = s.progress,
    locked = !!task || s.busy;
  return (
    <>
      {(task || msg || s.busy) && (
        <div className="notice" role="status">
          {task === "upload" && percent < 100
            ? "上传中 " + percent + "%"
            : s.busy
              ? s.stage || "正在处理"
              : task
                ? "正在处理…"
                : msg}
        </div>
      )}
      <div className="hub">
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
          {task === "upload" && (
            <progress max="100" value={percent < 100 ? percent : undefined} />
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
          {s.local?<p>扫码配对需要手机可访问的上传地址。请设置 OH_BIND 为服务器的 VPN 地址，或单独配置 OH_UPLOAD_BIND / OH_UPLOAD_URL。</p>:<>
            <div><button className="pick scan" disabled={locked} onClick={()=>act("qr")}>
              <svg width="17" height="17" viewBox="0 0 16 16" fill="none" stroke="currentColor" strokeWidth="1.5" aria-hidden="true"><path d="M1 1h5v5H1zM10 1h5v5h-5zM1 10h5v5H1zM10 9v3h3v3M15 9v2M9 15h2"/></svg>
              {qr?"刷新二维码":"扫码配对 iPhone"}</button>
              {qr&&<button onClick={()=>setQr(null)}>隐藏</button>}
            </div>
            {qr&&<div ref={scanBox} className="pair-box">
              <svg style={{width:qr.size*Math.floor(268/qr.size),maxWidth:"100%"}} role="img" aria-label="iPhone 配对二维码" viewBox={"0 0 "+qr.size+" "+qr.size} shapeRendering="crispEdges"><path d={qr.path} fill="#000"/></svg>
              <strong>用 iPhone 相机扫码 · {Math.floor(left/60)}:{String(left%60).padStart(2,"0")}</strong>
              <small>领取后复制整段配置，下载指令并粘贴一次。请勿分享二维码，重新生成会使上一份待配对配置失效。</small>
            </div>}
            <small>{s.address}</small>
          </>}
          <details><summary>手动安装与令牌管理</summary>
            <div className="extras">
            <a className="pick" href="/OneHealth.shortcut" download><Download/>下载指令</a>
            <button disabled={locked} onClick={()=>act("pair")}>{s.paired?"重置令牌":"生成上传令牌"}</button>
            <button disabled={locked} onClick={()=>act("revoke")}>撤销配对</button>
            </div>
            {key&&<div className="secret">复制整段配置后隐藏。<code>{s.address+"|"+key}</code>
              <button onClick={()=>show("")}>隐藏</button></div>}
          </details>
          <details>
            <summary>安装、授权与定时同步</summary>
            <p>
              在 iPhone 打开下载的指令，按提示粘贴整段配置。未出现提示时编辑第一个文本。只在可信加密网络或
              HTTPS 上使用，不要分享已填令牌的指令。
            </p>
            <p>
              解锁后运行一次并授权。若提示健康项目过多，在设置 → App → 快捷指令
              → 高级中允许共享大量数据。确认上方时间更新后，将原自动化改为运行
              OneHealth Web，可设 08、12、18、23 点立即运行。
            </p>
            <p>
              每天首次回看 48 小时，当天再次运行重叠 30 分钟。每次另回填 15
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
          <p>{s.syncing ? "同步中…" : s.coros}</p>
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
                (s.scope.workouts ? "及训练" : "")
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
              onChange={(e) => edit({ ...scope, workouts: e.target.checked })}
            />
            训练摘要
          </label>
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
                (!scope.metrics.length && !scope.workouts)
              }
              onClick={() => act("scope", scope)}
            >
              保存共享范围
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
type Lap = {
  distance: number;
  time: number;
  avgHr?: number;
  avgPower?: number;
  avgCadence?: number;
};
type Extra = { details?: Record<string, number | string>; laps: Lap[] };
export function TrainingDetail({ start }: { start: string }) {
  const [extra, set] = useState<Extra>();
  useEffect(() => {
    let live = true;
    fetch("/api/training", { headers })
      .then((r) => r.json())
      .then((v) => {
        if (live) set(v?.[start]);
      })
      .catch(() => {});
    return () => {
      live = false;
    };
  }, [start]);
  if (!extra) return null;
  const labels: Record<string, string> = {
    load: "训练负荷",
    aerobic: "有氧效果",
    anaerobic: "无氧效果",
    ascent: "爬升 m",
    cadence: "步频 spm",
    power: "功率 W",
    stride: "步幅 m",
    contact: "触地 ms",
    oscillation: "垂直振幅 cm",
    bestKm: "最快公里",
  };
  const rows = extra.laps
    .filter((l) => l.distance > 0 && l.time > 0)
    .map((l) => ({ ...l, pace: Math.round((l.time * 100000) / l.distance) }));
  const best = Math.min(...rows.map((l) => l.pace));
  return (
    <>
      <div className="extras">
        {Object.entries(extra.details || {}).map(([k, v]) => (
          <span key={k}>
            {labels[k] || k} <b>{v}</b>
          </span>
        ))}
      </div>
      {!!rows.length && (
        <div className="splits">
          <table>
            <thead>
              <tr>
                {[
                  "分圈",
                  "距离 km",
                  "配速 /km",
                  "心率 bpm",
                  "步频 spm",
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
                    {Math.floor(l.pace / 60)}′
                    {String(l.pace % 60).padStart(2, "0")}″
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
