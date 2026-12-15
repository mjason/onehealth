import {useMemo, useState} from "./react.js";

type Point = [number, ...Array<number|null>];
type Metric = {label:string; unit:string; color:string; index:number; factor?:number; pace?:boolean};
const time = (seconds:number) => {
  const n=Math.round(seconds);
  return Math.floor(n/60)+":"+String(n%60).padStart(2,"0");
};
function route(points:Point[]) {
  let left=Infinity,right=-Infinity,bottom=Infinity,top=-Infinity;
  for(const [,x,y] of points){
    if(x==null || y==null) continue;
    left=Math.min(left,x);right=Math.max(right,x);
    bottom=Math.min(bottom,y);top=Math.max(top,y);
  }
  if(!(right-left>1 || top-bottom>1)) return null;
  const scale=Math.min(328/(right-left),192/(top-bottom));
  const project=(x:number,y:number)=>[200+(x-(left+right)/2)*scale,132-(y-(top+bottom)/2)*scale];
  let path="",last=-Infinity;
  const fixes=points.map(([t,x,y])=>{
    if(x==null || y==null){last=-Infinity;return null}
    const [a,b]=project(x,y);
    path+=(t-last>30?"M":"L")+a.toFixed(1)+" "+b.toFixed(1);
    last=t;
    return [a,b];
  });
  const unit=10**Math.floor(Math.log10(76/scale));
  const bar=[5,2,1].find(n=>n*unit*scale<=76)!*unit;
  return {path,fixes,first:fixes.find(Boolean)!,end:fixes.findLast(Boolean)!,bar,length:bar*scale};
}
function signal(points:Point[],m:Metric,full:boolean){
  const duration=points.at(-1)![0]||1;
  let max=-Infinity,min=Infinity;
  const data=points.map(p=>{
    const raw=p[m.index];
    if(raw==null || (m.pace && raw<=0)) return null;
    const n=raw*(m.factor??1);
    max=Math.max(max,n);min=Math.min(min,n);
    return n;
  });
  // A brief stop can compress a long steady run into a few pixels.
  // Focus changes only the visible domain. Readouts always use the original sample.
  let canFocus=false;
  if(m.pace && data.length>=100){
    const speeds=data.filter((x):x is number=>x!==null).sort((a,b)=>a-b);
    if(speeds.length>=100){
      const low=speeds[Math.floor(speeds.length*.02)];
      const high=speeds[Math.ceil(speeds.length*.98)-1];
      const margin=Math.max((high-low)*.3,high*.035);
      const floor=Math.max(min,low-margin), ceiling=Math.min(max,high+margin);
      canFocus=ceiling-floor<(max-min)*.7;
      if(canFocus && !full){min=floor;max=ceiling}
    }
  }
  const y=(n:number)=>max===min?50:95-(Math.max(min,Math.min(max,n))-min)/(max-min)*90;
  const clipped:{x:number;y:number}[]=[];
  let path="",last=-Infinity;
  for(let i=0;i<data.length;i++){
    const v=data[i],t=points[i][0];
    if(v===null){last=-Infinity;continue}
    const x=t/duration*600;
    if(v<min||v>max)clipped.push({x,y:y(v)});
    path+=(t-last>30?"M":"L")+x.toFixed(2)+" "+y(v).toFixed(2);
    last=t;
  }
  const format=(v:number|null)=>v==null?"—":m.pace?time(1000/v):v.toLocaleString("zh-CN",{maximumFractionDigits:1});
  return {duration,path,data,y,format,max,min,canFocus,clipped};
}
function compareHalves(points:Point[]){
  const duration=points.at(-1)![0];
  if(duration<120)return null;
  const half=duration/2;
  // Equal elapsed time windows. Ignore long recording gaps and unpaired measurements.
  const n=2*Math.min(60,Math.ceil(half/30)), width=duration/n;
  const bucket=()=>({seconds:0,meters:0,beats:0});
  const bins=Array.from({length:n},bucket), halves=[bucket(),bucket()];
  for(let i=1;i<points.length;i++){
    const [start,,,,speed,hr]=points[i-1],end=points[i][0];
    if(end<=start||end-start>10||speed==null||speed<0||!hr)continue;
    const first=Math.floor(start/width),last=Math.min(n-1,Math.floor(end/width));
    for(let j=first;j<=last;j++){
      const dt=Math.min(end,(j+1)*width)-Math.max(start,j*width);
      for(const b of [bins[j],halves[j<n/2?0:1]]){
        b.seconds+=dt;b.meters+=speed*dt;b.beats+=hr*dt;
      }
    }
  }
  if(halves.some(h=>h.seconds<half*.75||h.meters<=0))return null;
  const values=halves.map(b=>({pace:Math.round(b.seconds*1000/b.meters),hr:Math.round(b.beats/b.seconds)}));
  const lanes=["meters","beats"].map((k,index)=>{
    const v=bins.map(b=>b.seconds>=width/2?b[k as "meters"|"beats"]/b.seconds:null);
    const valid=v.filter((x):x is number=>x!==null);
    const lo=Math.min(...valid),hi=Math.max(...valid);
    const y=(x:number)=>hi===lo?40:72-64*(x-lo)/(hi-lo);
    let d="";
    v.forEach((x,i)=>{if(x!=null)d+=(v[i-1]==null?"M":"L")+((i+.5)*600/n).toFixed(2)+" "+y(x).toFixed(2)});
    const label=(x:number)=>index?Math.round(x):x>0?time(1000/x):"停";
    return {d,hi:label(hi),lo:label(lo),name:index?"心率":"配速",color:index?"#c95142":"#3663ba"};
  });
  return {duration,values,lanes,width,coverage:Math.round(100*(halves[0].seconds+halves[1].seconds)/duration)};
}
function SplitReview({points,cursor,seek}:{points:Point[];cursor:number;seek:(t:number)=>void}){
  const result=useMemo(()=>compareHalves(points),[points]);
  if(!result)return <p>前后半程对比需要至少 2 分钟记录，且每半程至少 75% 的时间同时有速度和心率数据。</p>;
  const {duration,values:[a,b],lanes,width,coverage}=result;
  const pace=b.pace-a.pace,hr=b.hr-a.hr;
  const description=(pace===0?"后半程配速持平":"后半程每公里"+(pace>0?"慢 ":"快 ")+Math.abs(pace)+" 秒")+"，心率"+(hr===0?"持平":(hr>0?"升高 ":"降低 ")+Math.abs(hr)+" bpm");
  const hint=pace>0&&hr>0?"如果目标是匀速跑，下次试着放慢起步，比较后半程。先排除上坡和停顿的影响。":pace<0&&hr>0?"提速时心率也在升高。若本次计划轻松跑，下次可用能否连续交谈来检查强度。":"下次在相似路线、相近心率下重复对比，观察后半程能否保持配速。";
  return <div className="split-review">
    <h2>前后半程对比</h2>
    <div className="split-halves">{[a,b].map((v,i)=><div key={i}>
      <small>{i?"后半程":"前半程"} · {time(i*duration/2)} – {time((i+1)*duration/2)}</small>
      <strong>{time(v.pace)} <small>/km</small>　{v.hr} <small>bpm</small></strong>
    </div>)}</div>
    <div className="paired-lines">
      {lanes.map(l=><div key={l.name}>
        <span style={{color:l.color}}>{l.name}</span>
        <div><small>{l.hi}</small><small>{l.lo}</small></div>
        <svg viewBox="0 0 600 80" preserveAspectRatio="none" role="img" aria-label={l.name+"随时间变化"}>
          <path d="M0 8H600M0 40H600M0 72H600" stroke="#dfe8eb" vectorEffect="non-scaling-stroke"/>
          <path d={l.d} fill="none" stroke={l.color} strokeWidth="2.2" strokeLinejoin="round" vectorEffect="non-scaling-stroke"/>
        </svg>
      </div>)}
      <div className="time-rule"><i style={{left:100*points[cursor][0]/duration+"%"}}/>
        <input type="range" aria-label="对比图时间" min={0} max={duration} value={points[cursor][0]} onChange={e=>seek(Number(e.target.value))}/>
      </div>
    </div>
    <div className="row split-times"><small>0:00</small><small>{time(duration/2)}</small><small>{time(duration)}</small></div>
    <div className="split-cursor">选中 {time(points[cursor][0])}　{points[cursor][4]!>0?time(1000/points[cursor][4]!)+"/km":"—"}　{points[cursor][5]??"—"} bpm</div>
    <div className="split-interpret"><strong>{description}</strong><div>{hint}</div></div>
    <small>按经过时间平分，取速度与心率同时有效的时段，有效覆盖 {coverage}%。每段约 {Math.round(width)} 秒，配速按速度绘制，越高越快。</small>
  </div>
}

export function Track({points,run,cycle}:{points:Point[];run:boolean;cycle:boolean}){
  const [selected,select]=useState(0);
  const [full,setFull]=useState(false);
  const [cursor,move]=useState(Math.floor(points.length/2));
  const map=useMemo(()=>route(points),[points]);
  const options=useMemo(()=>{
    const metrics:Metric[]=[
      run ? {index:4,label:"配速",unit:"/km",pace:true,color:"#395eb1"} : {index:4,label:"速度",unit:"km/h",factor:3.6,color:"#395eb1"},
      {index:5,label:"心率",unit:"bpm",color:"#c44942"},
      {index:8,label:"海拔",unit:"m",color:"#147662"},
      {index:6,label:cycle?"踏频":"步频",unit:cycle?"rpm":"spm",color:"#7954bd"},
      {index:7,label:"功率",unit:"W",color:"#c36a22"},
      {index:9,label:"触地",unit:"ms",color:"#147662"},
      {index:10,label:"步幅",unit:"cm",factor:0.1,color:"#395eb1"},
      {index:11,label:"垂直振幅",unit:"cm",factor:0.1,color:"#7954bd"},
    ];
    return metrics.filter(m=>(run || m.index<9) && (run||cycle||m.index!==6) &&
      points.some(p=>p[m.index]!=null && (m.index===8 || p[m.index]!>0)));
  },[points,run,cycle]);
  const metric=options[selected]||options[0];
  const plot=useMemo(()=>metric&&signal(points,metric,full),[points,metric,full]);
  const fix=map?.fixes[cursor], p=points[cursor];
  const distance=p[3]==null?"":(p[3]/1000).toFixed(2)+" km";
  function seek(t:number){
    let a=0,b=points.length-1;
    while(a<b){const mid=(a+b)>>1;if(points[mid][0]<t)a=mid+1;else b=mid}
    move(a && t-points[a-1][0]<points[a][0]-t?a-1:a);
  }
  if(!plot && !map) return <p>该文件没有可用的轨迹或传感器数据。</p>;
  return <><div className={"track"+(map&&plot?" paired":"")}>
    {map && <div className="route-map">
      <div className="row"><strong>GPS 轨迹</strong><span>↑ 北</span></div>
      <svg viewBox="0 0 400 270" role="img" aria-label="GPS 轨迹，绿色起点，橙色终点">
        <path d={map.path} stroke="#072e33" strokeWidth="8" strokeLinecap="round" strokeLinejoin="round" fill="none"/>
        <path d={map.path} stroke="#6aebcd" strokeWidth="3.6" strokeLinecap="round" strokeLinejoin="round" fill="none"/>
        <circle cx={map.first[0]} cy={map.first[1]} r="7" fill="#36d398" stroke="white" strokeWidth="2"/>
        <rect x={map.end[0]-5} y={map.end[1]-5} width="10" height="10" rx="2" fill="#ff9c54" stroke="white" strokeWidth="2"/>
        {fix && <g><circle cx={fix[0]} cy={fix[1]} r="14" fill="#a1d6ff66"/><circle cx={fix[0]} cy={fix[1]} r="6" fill="#2485fc" stroke="white" strokeWidth="3"/></g>}
        <path d={"M16 249v5h"+map.length+"v-5"} stroke="white" fill="none" strokeWidth="1.6"/>
        <text x={22+map.length} y="255" fill="white" fontSize="13">{map.bar>=1000?map.bar/1000+" km":map.bar+" m"}</text>
      </svg>
      <div className="row"><span><b>●</b> 起点　<em>■</em> 终点</span><span>{fix?distance:"当前位置无定位"}</span></div>
    </div>}
    {plot && <div className="signal">
      <div className="signal-head">
      <div className="signal-tabs">{options.map((m,i)=><button key={m.label} aria-pressed={m===metric}
        onClick={()=>select(i)}>{m.label}</button>)}</div>
      {plot.canFocus && <button className="signal-range" onClick={()=>setFull(!full)}>{full?"聚焦主要配速":"显示完整范围"}</button>}
      </div>
      <div className="row signal-value">
        <strong style={{color:metric.color}}>{plot.format(plot.data[cursor])} <small>{metric.unit}</small></strong>
        <span>{!map && distance && distance+" · "}{time(p[0])}</span>
      </div>
      <div className="wave">
        <div className="signal-scale">
          {plot.max!==plot.min && <small style={{top:"5%"}}>{plot.format(plot.max)}</small>}
          <small style={{top:"50%"}}>{plot.format((plot.max+plot.min)/2)}</small>
          {plot.max!==plot.min && <small style={{top:"95%"}}>{plot.format(plot.min)}</small>}
        </div>
        <div className="wave-line" onPointerMove={e=>{
          if(e.pointerType!=="mouse")return;
          const box=e.currentTarget.getBoundingClientRect();
          seek((e.clientX-box.left)*plot.duration/box.width);
        }}>
          <svg viewBox="0 0 600 100" preserveAspectRatio="none" aria-hidden="true">
            <path d="M0 5H600M0 50H600M0 95H600" stroke="#dce5e7" strokeWidth="1" vectorEffect="non-scaling-stroke"/>
            <path d={plot.path} stroke={metric.color} strokeWidth="1.65" strokeLinejoin="round" fill="none" vectorEffect="non-scaling-stroke"/>
          </svg>
          {plot.clipped.map(({x,y},index)=><span key={index} className="signal-limit" style={{left:x/6+"%",top:y+"%"}}/>)}
          <i style={{left:p[0]/plot.duration*100+"%"}}>
            {plot.data[cursor]!=null && <b style={{top:plot.y(plot.data[cursor]!)+"%",background:metric.color}}/>}
          </i>
          <input type="range" aria-label="训练时间" min="0" max={plot.duration} value={p[0]} aria-valuetext={time(p[0])}
            onChange={e=>seek(Number(e.target.value))} onKeyDown={e=>{
              if(e.key==="ArrowRight"||e.key==="ArrowLeft"){e.preventDefault();move(Math.max(0,Math.min(points.length-1,cursor+(e.key==="ArrowRight"?1:-1))))}
            }}/>
        </div>
      </div>
      <div className="signal-ticks">{[0,.25,.5,.75,1].map(v=><small key={v} style={{left:v*100+"%"}}>{time(plot.duration*v)}</small>)}</div>
      <div className="at-time">{options.filter(m=>m!==metric).slice(0,4).map(m=>{
        const v=p[m.index];
        return <span key={m.label}>{m.label} <b>{v==null?"—":m.pace?(v>0?time(1000/v):"—"):Number((v*(m.factor??1)).toFixed(1))}</b> {m.unit}</span>
      })}</div>
      <small className="signal-help">滑动查看{map?"对应位置与数据":"数据"}{metric.pace?" · 越高越快":""}{plot.clipped.length>0 && <span>橙点表示超出范围的采样</span>}</small>
    </div>}
  </div>
  {run && <SplitReview points={points} cursor={cursor} seek={seek}/>}</>
}
