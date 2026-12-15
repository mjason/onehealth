import {useState,useEffect,useRef,memo} from "./react.js";

// Never interpret model output as HTML. Incomplete inline marks remain text until closed.
function inline(line:string){
  const re=/(`[^`\n]+`|\*\*[^*\n]+\*\*|__[^_\n]+__|~~[^~\n]+~~|\*[^*\n]+\*|\[[^\]\n]+\]\(https?:\/\/[^)\s]+\))/g;
  return line.split(re).map((s,i)=>{
    if(i%2===0)return s;
    const inner=s.slice(2,-2);
    if(s[0]==="`")return <code key={i}>{s.slice(1,-1)}</code>;
    if(s.startsWith("~~"))return <del key={i}>{inner}</del>;
    if(s[0]==="["){
      const at=s.indexOf("](");
      return <a key={i} href={s.slice(at+2,-1)} target="_blank" rel="noopener noreferrer">{s.slice(1,at)}</a>;
    }
    if(s.startsWith("**")||s.startsWith("__"))return <strong key={i}>{inner}</strong>;
    return <em key={i}>{s.slice(1,-1)}</em>;
  });
}
const cells=(s:string)=>s.trim().replace(/^\||\|$/g,"").split("|").map(x=>x.trim());
const bullet=/^\s*(?:(\d+)[.)]|[-*+])\s+(.+)/;
export const Markdown=memo(function Markdown({text}:{text:string}){
  const lines=text.replace(/\r\n?/g,"\n").split("\n"),blocks=[];
  const table=(i:number)=>lines[i]?.includes("|")&&lines[i+1]?.includes("|")&&cells(lines[i+1]).every(s=>/^:?-{2,}:?$/.test(s));
  let i=0;
  while(i<lines.length){
    const k=i,line=lines[i++].trim();
    if(!line)continue;
    if(line.startsWith("```")){
      const body=[];
      while(i<lines.length&&!lines[i].trimStart().startsWith("```"))body.push(lines[i++]);
      i++;blocks.push(<pre key={k}><code>{body.join("\n")}</code></pre>);continue;
    }
    const head=line.match(/^(#{1,6})\s+(.+)/);
    if(head){const H=head[1].length<=2?"h3":"h4";blocks.push(<H key={k}>{inline(head[2])}</H>);continue}
    if(/^(---+|\*\*\*+|___+)$/.test(line)){blocks.push(<hr key={k}/>);continue}
    if(table(k)){
      const columns=cells(line),rows=[];i++;
      while(i<lines.length&&lines[i].includes("|"))rows.push(cells(lines[i++]));
      blocks.push(<div className="md-scroll" key={k}><table><thead><tr>{columns.map((c,j)=><th key={j}>{inline(c)}</th>)}</tr></thead>
        <tbody>{rows.map((r,n)=><tr key={n}>{columns.map((_,j)=><td key={j}>{inline(r[j]||"")}</td>)}</tr>)}</tbody></table></div>);continue;
    }
    const item=line.match(bullet);
    if(item){
      const List=item[1]?"ol":"ul",items=[item[2]];
      while(i<lines.length){
        const next=lines[i].match(bullet);
        if(!next||!!next[1]!==!!item[1])break;
        items.push(next[2]);i++;
      }
      blocks.push(<List key={k} start={item[1]?Number(item[1]):undefined}>{items.map((s,j)=><li key={j}>{inline(s)}</li>)}</List>);continue;
    }
    if(line.startsWith(">")){blocks.push(<blockquote key={k}>{inline(line.slice(1).trim())}</blockquote>);continue}
    blocks.push(<p key={k}>{inline(line)}</p>);
  }
  return <div className="md">{blocks}</div>;
});

export async function readAnswer(res:Response,update:(text:string,stage:string)=>void){
  if(!res.headers.get("content-type")?.includes("application/x-ndjson"))return res.json();
  const reader=res.body!.getReader(),decoder=new TextDecoder();
  let buf="",answer="";
  for(;;){
    const {value,done}=await reader.read();
    if(done)throw Error("连接已中断，正在重新读取对话。");
    buf+=decoder.decode(value,{stream:true});
    const events=buf.split("\n");buf=events.pop()!;
    for(const line of events){
      if(!line.trim())continue;
      const e=JSON.parse(line);
      if(e.error)throw Error(e.error===409?"对话已更新，请确认后重试。":e.error===429?"助理正在回答上一条问题。":e.error===400?"请检查输入，不要发送密钥或密码。":e.error===507?"回答未能保存，请检查存储空间。":"助理未能完成回答，请检查模型服务或网络。");
      if(e.done)return e.done;
      if(e.stage){answer="";update("",e.stage)}
      if(e.delta){answer+=e.delta;update(answer,"")}
    }
  }
}
export type Forecast={id:string;current:Record<string,number|string>;hourly:Record<string,number[]>;until:number};
function sky(code:number){
  if(!Number.isFinite(code))return "本地";
  if(code===0)return "晴";
  if(code<=3)return code===3?"阴":"多云";
  if(code<=48)return "雾";
  if(code>=95)return "雷暴";
  if(code>=71&&code<=77||code>=85)return "雪";
  return "雨";
}
const preference="onehealth.weather";
function optedOut(){
  try{return localStorage.getItem(preference)==="off"}catch{return false}
}
export function useWeather(visible:boolean){
  const [value,change]=useState<Forecast|null>(null);
  const [message,setMessage]=useState(""),[loading,setLoading]=useState(false);
  const [enabled,setEnabled]=useState(()=>!optedOut());
  const cache=useRef<Forecast|null>(null);
  const pending=useRef<Promise<Forecast|null>|null>(null);
  const retry=useRef(0),generation=useRef(0);
  function cancel(){
    generation.current++;
    pending.current=null;
    setLoading(false);
  }
  function enable(on:boolean){
    try{localStorage.setItem(preference,on?"on":"off")}catch{}
    cancel();setEnabled(on);retry.current=0;cache.current=null;change(null);setMessage("");
    if(on)locate(true);
  }
  function locate(force=false):Promise<Forecast|null>{
    if(!force&&(!enabled||!visible||document.hidden||optedOut()))return Promise.resolve(null);
    if(!force&&cache.current&&cache.current.until>Date.now())return Promise.resolve(cache.current);
    if(pending.current)return pending.current;
    if(!force&&retry.current>Date.now())return Promise.resolve(null);
    if(!isSecureContext||!navigator.geolocation){
      setMessage("请通过 HTTPS 打开，并启用浏览器定位");return Promise.resolve(null);
    }
    const id=++generation.current;
    cache.current=null;change(null);setLoading(true);setMessage("");
    const job=new Promise<GeolocationPosition>((resolve,reject)=>{
      navigator.geolocation.getCurrentPosition(resolve,reject,{timeout:9000,maximumAge:300000});
    }).then(async pos=>{
      if(generation.current!==id||optedOut())return null;
      const res=await fetch("/api/weather",{method:"POST",headers:{"X-OneHealth":"1","Content-Type":"application/json"},
        body:JSON.stringify({latitude:+pos.coords.latitude.toFixed(1),longitude:+pos.coords.longitude.toFixed(1)})});
      if(!res.ok)throw Error();
      const data=await res.json();
      if(generation.current!==id||optedOut())return null;
      const snapshot={...data,until:Date.now()+15*60000};
      cache.current=snapshot;change(snapshot);return snapshot;
    }).catch(e=>{
      if(generation.current===id){
        retry.current=e.code===1?Infinity:Date.now()+60000;
        setMessage(e.code===1?"定位被拒绝，可在网站设置中允许":"天气暂不可用，仍可继续对话");
      }
      return null;
    }).finally(()=>{
      if(generation.current===id){pending.current=null;setLoading(false)}
    });
    pending.current=job;
    return job;
  }
  useEffect(()=>{
    if(!visible||!enabled)return;
    const refresh=()=>{if(!document.hidden)locate()};
    const sync=(e:StorageEvent)=>{if(e.key===preference){cancel();cache.current=null;change(null);retry.current=0;setEnabled(!optedOut())}};
    refresh();
    const timer=setInterval(refresh,30000);
    document.addEventListener("visibilitychange",refresh);
    window.addEventListener("storage",sync);
    return ()=>{cancel();clearInterval(timer);document.removeEventListener("visibilitychange",refresh);window.removeEventListener("storage",sync)};
  },[visible,enabled]);
  async function forQuestion(){
    // Do not block a question indefinitely on a browser permission dialog.
    const item=await Promise.race([locate(),new Promise<null>(resolve=>setTimeout(()=>resolve(null),6000))]);
    return !optedOut()?item?.id:undefined;
  }
  return {value,message,loading,enabled,enable,forQuestion};
}
export function Weather({weather,info,show}:{weather:ReturnType<typeof useWeather>;info:boolean;show:(v:boolean)=>void}){
  const {value,message,loading,enabled,enable}=weather;
  const c=value?.current;
  return <>
    <button type="button" className={c?"has-weather":""} title={message||"本地天气"} aria-label="使用本地天气" aria-expanded={info} onClick={()=>show(!info)}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d="M12 2v2M4 10H2m3-7 2 2m10 0 2-2M6 14a6 6 0 1 1 11-5"/><path d="M9 21a4 4 0 0 1 0-8 5.5 5.5 0 0 1 10.5 1A3.6 3.6 0 0 1 19 21Z"/></svg>
      {loading?"定位中":message?"重试":c?c.temperature_2m+"°":"天气"}
    </button>
    {info&&<div className="composer-flyout weather-info">
      {message&&<div role="status">{message}</div>}
      {c&&<div><strong>{sky(+c.weather_code)} {c.temperature_2m}°C · 体感 {c.apparent_temperature}°C</strong><br/>{String(c.time).replace("T"," ")} · 湿度 {c.relative_humidity_2m}% · 风速 {c.wind_speed_10m} km/h · 阵风 {c.wind_gusts_10m} km/h · 降水 {c.precipitation} mm</div>}
      定位取整至 0.1° 后，经服务器向 <a href="https://open-meteo.com/" target="_blank" rel="noreferrer">Open-Meteo</a> 查询。打开助理时自动查询，约每 15 分钟更新。模型接收天气和逐小时预报，不接收坐标。
      <div className="agent-tabs">
        <button onClick={()=>{enable(true);show(false)}} disabled={loading}>{c?"刷新天气":"定位并获取天气"}</button>
        {enabled&&<button onClick={()=>{enable(false);show(false)}}>关闭自动天气</button>}
      </div>
    </div>}
  </>
}
