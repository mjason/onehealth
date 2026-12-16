import {useState,useEffect,useRef} from "./react.js";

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
export type Forecast={source:string;place:string;id:string;current:Record<string,number|string>;hourly:Record<string,number[]>;until:number};
function sky(code:number){
  if(!Number.isFinite(code))return "本地";
  if(code===0)return "晴";
  if(code<=3)return code===3?"阴":"多云";
  if(code<=48)return "雾";
  if(code>=95)return "雷暴";
  if(code>=71&&code<=77||code>=85)return "雪";
  return "雨";
}
const preference="onehealth.weather",lastKey="onehealth.lastLocation",cityKey="onehealth.manualCity";
function stored(key:string){
  try{return localStorage.getItem(key)||""}catch{return ""}
}
function store(key:string,value:string){
  try{if(value)localStorage.setItem(key,value);else localStorage.removeItem(key)}catch{}
}
function optedOut(){return stored(preference)==="off"}
type Point={latitude:number;longitude:number};
function previous():Point|null{
  try{
    const p=JSON.parse(stored(lastKey));
    if(Number.isFinite(p.latitude)&&Number.isFinite(p.longitude))return {latitude:p.latitude,longitude:p.longitude};
  }catch{}
  return null;
}
async function position(){
  const last=previous();
  try{
    if(!isSecureContext||!navigator.geolocation)throw Error("定位需要 HTTPS 和浏览器定位权限");
    const pos=await new Promise<GeolocationPosition>((resolve,reject)=>{
      navigator.geolocation.getCurrentPosition(resolve,reject,{timeout:last?3500:9000,maximumAge:300000});
    });
    return {latitude:+pos.coords.latitude.toFixed(1),longitude:+pos.coords.longitude.toFixed(1)};
  }catch{
    if(last)return {last};
    throw Error("未获取到定位，请输入城市或允许浏览器定位");
  }
}
export function useWeather(visible:boolean){
  const [value,change]=useState<Forecast|null>(null);
  const [message,setMessage]=useState(""),[loading,setLoading]=useState(false);
  const [enabled,setEnabled]=useState(()=>!optedOut());
  const manual=useRef(stored(cityKey)),cache=useRef<Forecast|null>(null);
  const pending=useRef<Promise<Forecast|null>|null>(null);
  const retry=useRef(0),generation=useRef(0);
  function cancel(){
    generation.current++;
    pending.current=null;
    setLoading(false);
  }
  function enable(on:boolean){
    store(preference,on?"on":"off");
    store(cityKey,"");manual.current="";
    cancel();setEnabled(on);retry.current=0;cache.current=null;change(null);setMessage("");
    if(on)locate(true);else store(lastKey,"");
  }
  function locate(force=false,place=manual.current):Promise<Forecast|null>{
    if(!force&&(!enabled||!visible||document.hidden||optedOut()))return Promise.resolve(null);
    if(pending.current&&!force)return pending.current;
    if(!force&&cache.current&&cache.current.until>Date.now())return Promise.resolve(cache.current);
    if(!force&&retry.current>Date.now())return Promise.resolve(null);
    const id=++generation.current;
    setLoading(true);setMessage("");
    const job=(async()=>{
      const query=place?{place}:await position();
      if(generation.current!==id||(!force&&optedOut()))return null;
      if("latitude" in query)store(lastKey,JSON.stringify(query));
      const res=await fetch("/api/weather",{method:"POST",headers:{"X-OneHealth":"1","Content-Type":"application/json"},
        body:JSON.stringify(query)});
      if(!res.ok)throw Error([400,404].includes(res.status)?"未找到这个地点，请试试完整城市名":"天气服务暂不可用，请稍后重试");
      const data=await res.json();
      if(generation.current!==id||(!force&&optedOut()))return null;
      if(place){
        manual.current=data.place.split(" · ")[0];
        store(cityKey,manual.current);store(preference,"on");setEnabled(true);
      }
      const snapshot={...data,until:Date.now()+15*60000};
      cache.current=snapshot;change(snapshot);retry.current=0;return snapshot;
    })().catch(e=>{
      if(generation.current===id){
        retry.current=Date.now()+60000;
        if(!cache.current||cache.current.until<=Date.now()){cache.current=null;change(null)}
        setMessage(e instanceof TypeError?"天气服务连接失败":e.message);
      }
      return null;
    }).finally(()=>{
      if(generation.current===id){pending.current=null;setLoading(false)}
    });
    pending.current=job;
    return job;
  }
  useEffect(()=>{
    if(!visible)return;
    const refresh=()=>{if(enabled&&!document.hidden)locate()};
    const sync=(e:StorageEvent)=>{
      if(e.key!==preference&&e.key!==cityKey)return;
      cancel();cache.current=null;change(null);retry.current=0;manual.current=stored(cityKey);
      setEnabled(!optedOut());refresh();
    };
    refresh();
    const timer=setInterval(refresh,30000);
    document.addEventListener("visibilitychange",refresh);
    window.addEventListener("storage",sync);
    return ()=>{cancel();clearInterval(timer);document.removeEventListener("visibilitychange",refresh);window.removeEventListener("storage",sync)};
  },[visible,enabled]);
  async function forQuestion(question:string,signal:AbortSignal){
    if(!enabled||optedOut())return;
    if(!/天气|气温|户外|室外|风速|下雨|训练|跑步/.test(question))return cache.current&&cache.current.until>Date.now()?cache.current.id:undefined;
    const item=await Promise.race([locate(),new Promise<null>(resolve=>signal.addEventListener("abort",()=>resolve(null),{once:true})),new Promise<null>(resolve=>setTimeout(()=>resolve(null),previous()?5500:2000))]);
    return !optedOut()?item?.id:undefined;
  }
  return {value,message,loading,enabled,enable,forQuestion,choose:(city:string)=>locate(true,city)};
}
export function Weather({weather,info,toggle,close}:{weather:ReturnType<typeof useWeather>;info:boolean;toggle:()=>void;close:()=>void}){
  const {value,message,loading,enabled,enable}=weather;
  const [place,setPlace]=useState("");
  const city=value?.place===value?.source?"":value?.place?.split(" · ")[0].replace(/附近$/,"");
  const example="我在合肥，结合今天的天气和我的恢复状态，适合跑步吗？";
  const c=value?.current;
  return <>
    <button type="button" className="weather-chip" data-attached={!!c} aria-describedby={!info&&!loading?"weather-help":undefined} aria-label="设置天气地点" aria-expanded={info} onClick={toggle}>
        <svg width="18" height="18" viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth="1.8" strokeLinecap="round"><path d="M12 2v2M4 10H2m3-7 2 2m10 0 2-2M6 14a6 6 0 1 1 11-5"/><path d="M9 21a4 4 0 0 1 0-8 5.5 5.5 0 0 1 10.5 1A3.6 3.6 0 0 1 19 21Z"/></svg>
      {loading?"查询中":c?<>{value?.source==="上次定位"&&<small>上次</small>}{city&&<span>{city}</span>}{c.temperature_2m}°</>:"天气"}
    </button>
    {!info&&!loading&&<div id="weather-help" role="tooltip">
      {c?<>{value?.source} · {value?.place} · {sky(+c.weather_code)} · 体感 {c.apparent_temperature}°C</>:<>
        <strong>{message||"自动定位已关闭"}</strong>
        在提问中写上城市，助理就会查询当地天气。<br/>例如「{example}」
      </>}
    </div>}
    {info&&<div className="composer-flyout weather-info">
      <form className="location-form" onSubmit={async e=>{
        e.preventDefault();
        if(place.trim()&&await weather.choose(place.trim()))setPlace("");
      }}>
        <input aria-label="城市或地址" placeholder="输入城市或含城市名的地址" maxLength={160} value={place} onChange={e=>setPlace(e.target.value)}/>
        <button disabled={!place.trim()} type="submit">设为常用</button>
      </form>
      {message&&<div role="alert">{message}</div>}
      {loading&&<div role="status">正在查询天气…</div>}
      {c&&<div className="weather-reading">
        <strong>{value?.place} · {sky(+c.weather_code)} {c.temperature_2m}°C</strong>
        {value?.source} · {String(c.time).replace("T"," ")} · 体感 {c.apparent_temperature}°C<br/>
        湿度 {c.relative_humidity_2m}% · 风速 {c.wind_speed_10m} km/h · 降水 {c.precipitation} mm
      </div>}
      <p>{value?.source==="上次定位"?"本次定位失败，已按上次的位置重新查询。":value?.source==="手动设置"?"已固定此城市，切换到自动定位后取消固定。":"也可以在提问中直接指定城市，临时查询当地天气。"}</p>
      <details className="weather-source"><summary>定位与数据来源</summary>城市名按附近城市估算。定位取整至 0.1° 后，经服务器向 <a href="https://open-meteo.com/" target="_blank" rel="noreferrer">Open-Meteo</a> 查询。此浏览器只保存最近的粗略位置和手动选择的城市。关闭自动天气会清除两者。提问中指定的地点优先。<br/>城市数据来自 <a href="https://www.geonames.org/" target="_blank" rel="noreferrer">GeoNames</a>（<a href="https://creativecommons.org/licenses/by/4.0/" target="_blank" rel="noreferrer">CC BY 4.0</a>，已筛选、取整并本地化）。</details>
      <div className="agent-tabs">
        <button onClick={()=>{setPlace("");enable(true)}}>{value?.source==="手动设置"?"切换到自动定位":c?"重新定位":"自动定位"}</button>
        {enabled&&<button onClick={()=>{enable(false);close()}}>关闭自动天气</button>}
      </div>
    </div>}
  </>
}
