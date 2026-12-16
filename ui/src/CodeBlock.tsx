import {Fragment,memo,useLayoutEffect,useMemo,useRef,useState} from "./react.js";

const languages:Record<string,string>={
  js:"JavaScript",javascript:"JavaScript",jsx:"JavaScript",mjs:"JavaScript",
  ts:"TypeScript",tsx:"TypeScript",typescript:"TypeScript",json:"JSON",jsonc:"JSON",
  python:"Python",py:"Python",rs:"Rust",rust:"Rust",sql:"SQL",sh:"Shell",bash:"Shell",zsh:"Shell",shell:"Shell",
};
const keywords:Record<string,string>={
  JavaScript:"as async await break case catch class const continue debugger default delete do else export extends finally for from function get if import in instanceof let new of return set static super switch this throw try typeof var void while yield",
  TypeScript:"abstract declare enum implements interface keyof namespace private protected public readonly type unknown number string boolean any satisfies",
  Python:"and as assert async await break class continue def del elif else except finally for from global if import in is lambda not or pass raise return try while with yield",
  Rust:"as async await break const continue crate dyn else enum extern fn for if impl in let loop match mod move mut pub ref return self static struct super trait type unsafe use where while",
  SQL:"and as asc by case create delete desc distinct drop else end from group having in insert into is join left like limit not on or order right select set table then union update values when where with",
  Shell:"case do done echo elif else esac export fi for function if in local return then while",
};
const literal=/^(?:true|false|null|undefined|Infinity|NaN|None|True|False|Some|Ok|Err)$/;
const builtins=/^(?:Array|Object|Number|Date|String|Promise|JSON|Map|Set|Math|RegExp|Error|Boolean|Intl|console|data|library)$/;

// Sticky matching keeps incomplete strings and comments stable during streaming.
// Build text nodes only. Code and model output never become HTML.
function highlight(text:string,language:string){
  if(!Object.hasOwn(keywords,language)&&language!=="JSON")return text;
  const words=new Set((keywords[language]||"").split(" "));
  if(language==="TypeScript")keywords.JavaScript.split(" ").forEach(k=>words.add(k));
  const shell=language==="Shell"||language==="Python",sql=language==="SQL";
  const token=/\s+|"(?:\\[\s\S]|[^"\\\n])*"?|'(?:\\[\s\S]|[^'\\\n])*'?|`(?:\\[\s\S]|[^`\\])*`?|(?:0[xX][\da-fA-F_]+|0[bB][01_]+|0[oO][0-7_]+|(?:\d[\d_]*\.?\d*|\.\d+)(?:[Ee][+-]?\d+)?)n?|[$_\p{ID_Start}][$\p{ID_Continue}]*|./uy;
  const lines:React.ReactNode[][]=[[]];
  let i=0;
  function push(s:string,kind=""){
    const parts=s.split("\n");
    for(let j=0;j<parts.length;j++){
      if(j)lines.push([]);
      const line=lines[lines.length-1],part=parts[j];
      if(!part)continue;
      if(kind)line.push(<span key={line.length} className={"syntax-"+kind}>{part}</span>);
      else if(typeof line[line.length-1]==="string")line[line.length-1]+=part;
      else line.push(part);
    }
  }
  while(i<text.length){
    if(shell?text[i]==="#":text.startsWith(sql?"--":"//",i)){
      const end=text.indexOf("\n",i);
      push(text.slice(i,end<0?text.length:end),"comment");i=end<0?text.length:end;continue;
    }
    if(!shell&&text.startsWith("/*",i)){
      const end=text.indexOf("*/",i+2),stop=end<0?text.length:end+2;
      const parts=text.slice(i,stop).split(/(@[a-zA-Z]+(?:\s+\{[^}\n]*\})?)/);
      parts.forEach((part,n)=>push(part,n%2?"tag":"comment"));
      i=stop;continue;
    }
    token.lastIndex=i;
    const item=token.exec(text)?.[0]??text[i];
    const start=i;i+=item.length;
    const key=sql?item.toLowerCase():item;
    let kind="";
    if(/^["'`]/.test(item))kind=/^\s*:/.test(text.slice(i))?"property":"string";
    else if(/^(?:\d|\.\d)/.test(item)||literal.test(key))kind="literal";
    else if(/^[$_\p{ID_Start}]/u.test(item)){
      const next=text.slice(i).match(/^\s*(.)/)?.[1];
      if(words.has(key)&&text[start-1]!==".")kind="keyword";
      else if(next==="(")kind="function";
      else if(next===":"||text[start-1]===".")kind="property";
      else if(builtins.test(item))kind="builtin";
    }else if(item==="="&&text[i]===">"){push("=>","keyword");i++;continue}
    push(item,kind);
  }
  return lines.map((line,n)=><Fragment key={n}>{n>0?"\n":""}{lines.length>=4&&<span aria-hidden="true" className="line-no" data-line={n+1}/>}{line}</Fragment>);
}

export const CodeBlock=memo(function CodeBlock({text="",lang="js",label}:{text:string;lang?:string;label?:string}){
  const [wrap,toggle]=useState(true),[status,report]=useState("");
  const name=lang.trim().split(/\s+/)[0].toLowerCase();
  const language=Object.hasOwn(languages,name)?languages[name]:name?name.slice(0,24):/^\s*[{[]\s*"/.test(text)?"JSON":"JavaScript";
  // Closed history and module disclosures can contain thousands of tokens.
  // Keep the raw text searchable and defer coloring until first open.
  const root=useRef<HTMLDivElement>(null),[ready,activate]=useState(false);
  useLayoutEffect(()=>{
    const panel=root.current?.closest("details");
    if(!panel||panel.open){activate(true);return}
    const reveal=()=>{if(panel.open)activate(true)};
    panel.addEventListener("toggle",reveal);
    return ()=>panel.removeEventListener("toggle",reveal);
  },[]);
  const body=useMemo(()=>ready?highlight(text,language):text,[ready,text,language]);
  const copy=async()=>{
    try{await navigator.clipboard.writeText(text);report("已复制")}
    catch{report("请手动复制")}
    window.setTimeout(()=>report(""),1800);
  };
  return <div ref={root} className="source-block" data-wrap={wrap}>
    <div className="source-tools">
      <span>{label||language}</span>
      <button type="button" title="自动换行" aria-label="自动换行" aria-pressed={wrap} onClick={()=>toggle(!wrap)}>
        <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M3 5h18M3 11h14a4 4 0 0 1 0 8h-5m3-3-3 3 3 3M3 18h4"/></svg>
      </button>
      <button type="button" onClick={copy} aria-live="polite" title="复制代码">
        <svg viewBox="0 0 24 24" aria-hidden="true"><rect x="8" y="8" width="13" height="13" rx="3"/><path d="M15 5a2 2 0 0 0-2-2H6a3 3 0 0 0-3 3v7a2 2 0 0 0 2 2"/></svg>
        {status||"复制"}
      </button>
    </div>
    <pre tabIndex={0} aria-label={label||language}><code>{body}</code></pre>
  </div>
});
