import {CodeBlock} from "./CodeBlock.js";
import {memo} from "./react.js";

// Only emit React nodes. Neither raw HTML nor external images are mounted.
type Frame={mark:string,start:number,children:React.ReactNode[]};
const punctuation=/[\p{P}\p{S}]/u;
const eastAsian=/[\p{Script=Han}\p{Script=Hiragana}\p{Script=Katakana}\p{Script=Hangul}\u3000-\u303f\uff01-\uff60]/u;
const tokens=/\\[\x21-\x2f\x3a-\x40\x5b-\x60\x7b-\x7e]|`+|\*+|_+|~~|\[|<https?:\/\/|https?:\/\//gi;
const destination=/^\[([^\]\n]+)\]\((https?:\/\/(?:[^\s()<>"\\]|\([^\s()]*\))+)\)/i;
const bareURL=/^https?:\/\/[^\s<>"`*，。；：！？、（）【】《》「」『』“”‘’…]+/i;

function inline(text:string,live=false,inLink=false){
  const stack:Frame[]=[{mark:"",start:0,children:[]}];
  const top=()=>stack[stack.length-1];
  function close(formatted:boolean){
    const {mark,start,children}=stack.pop()!;
    if(!formatted){top().children.push(mark,...children);return}
    const Tag=mark==="~~"?"del":mark.length===2?"strong":"em";
    if(children.length)top().children.push(<Tag key={start}>{children}</Tag>);
  }
  const scan=new RegExp(tokens);
  let offset=0;
  for(let match; (match=scan.exec(text));){
    const at=match.index,token=match[0],end=scan.lastIndex;
    const nodes=top().children;
    if(at>offset)nodes.push(text.slice(offset,at));
    offset=end;
    if(token[0]==="\\"){nodes.push(token[1]);continue}
    if(token[0]==="`"){
      // A span can itself contain shorter runs of backticks.
      const ticks=/`+/g;
      ticks.lastIndex=end;
      let stop;
      while((stop=ticks.exec(text))&&stop[0]!==token){}
      if(!stop&&!live){nodes.push(token);continue}
      let code=text.slice(end,stop?.index??text.length).replace(/\n/g," ");
      if(/^ .* $/.test(code)&&code.trim())code=code.slice(1,-1);
      if(code)nodes.push(<code key={at}>{code}</code>);
      offset=scan.lastIndex=stop?ticks.lastIndex:text.length;
      continue;
    }
    if(token==="["||/^<?http/i.test(token)){
      if(inLink){nodes.push(token);continue}
      const rest=text.slice(at);
      const named=token==="["?destination.exec(rest):null;
      const angle=token[0]==="<"?/^<(https?:\/\/[^\s<>]+)>/i.exec(rest):null;
      let href=named?.[2]||angle?.[1]||"";
      if(!href&&/^http/i.test(token)){
        href=(bareURL.exec(rest)?.[0]||"").replace(/[.,;:!?~]+$/,"");
        const balance=(href.match(/\)/g)?.length||0)-(href.match(/\(/g)?.length||0);
        if(balance>0)href=href.slice(0,href.length-Math.min(balance,href.match(/\)+$/)?.[0].length||0));
        href=href.replace(/[\]}]+$/,"");
      }
      if(!href){
        // Never activate an unfinished destination during streaming.
        const pending=live&&token==="["&&/^\[([^\]\n]+)\]\([^\s)]*$/.exec(rest);
        if(pending){
          nodes.push(...inline(pending[1],false,true));
          offset=text.length;
          break;
        }
        nodes.push(token);continue;
      }
      try{new URL(href)}catch{nodes.push(token);continue}
      const length=named?.[0].length||angle?.[0].length||href.length;
      nodes.push(<a key={at} href={href} target="_blank" rel="noopener noreferrer">{named?inline(named[1],false,true):href}</a>);
      offset=scan.lastIndex=at+length;
      continue;
    }
    const prev=text[at-1]||" ",next=text[end]||" ";
    // Han text rarely has spaces around punctuation. Keep underscores in
    // identifiers literal, but allow **（重点）**和“中文” without extra spaces.
    const cjk=token[0]!=="_"&&(eastAsian.test(prev)||eastAsian.test(next));
    const left=!/\s/.test(next)&&(cjk||!punctuation.test(next)||/\s/.test(prev)||punctuation.test(prev));
    const right=!/\s/.test(prev)&&(cjk||!punctuation.test(prev)||/\s/.test(next)||punctuation.test(next));
    const canOpen=left&&(token[0]!=="_"||!right||punctuation.test(prev));
    const canClose=right&&(token[0]!=="_"||!left||punctuation.test(next));
    let marks=token;
    while(canClose&&stack.length>1&&marks.startsWith(top().mark)){
      marks=marks.slice(top().mark.length);
      close(true);
    }
    if(marks.length>3||stack.length>=24){top().children.push(marks);continue}
    if(canOpen){
      while(marks){
        const mark=marks.slice(0,2);
        stack.push({mark,start:end-marks.length,children:[]});
        marks=marks.slice(mark.length);
      }
    }else if(!(live&&end===text.length&&token[0]!=="_")){
      top().children.push(marks);
    }
  }
  if(offset<text.length)top().children.push(live?text.slice(offset).replace(/~$/,""):text.slice(offset));
  // Only the in-progress tail is provisionally closed. Stored text is immutable.
  while(stack.length>1)close(live);
  return top().children;
}

function cells(line:string){
  const parts:string[]=[];
  const row=line.trim().replace(/^\|/,"");
  let part="",ticks=0;
  for(let i=0;i<row.length;i++){
    if(row[i]==="\\"&&i+1<row.length){
      if(row[i+1]!=="|")part+="\\";
      part+=row[++i];continue;
    }
    if(row[i]==="`"){
      let count=1;
      while(row[i+count]==="`")count++;
      if(!ticks||count===ticks)ticks=ticks?0:count;
      part+=row.slice(i,i+count);i+=count-1;continue;
    }
    if(row[i]==="|"&&!ticks){parts.push(part.trim());part=""}
    else part+=row[i];
  }
  if(part||!row.endsWith("|"))parts.push(part.trim());
  return parts;
}
const bullet=/^( *)(?:(\d{1,9})(?:[.)][ \t　]+|[、）](?:[ \t　]+|(?=[\p{Script=Han}*「【])))|[-*+•][ \t　]+)(.+)$/u;
const fence=/^(`{3,}|~{3,})(.*)$/;
const heading=/^(#{1,6})(?:\s+|(?=[\p{Script=Han}【「]))(.+)/u;
const rule=/^(---+|\*\*\*+|___+)$/;
function tableAt(lines:string[],i:number){
  if(!lines[i]?.includes("|")||!lines[i+1]?.includes("|"))return false;
  const sep=cells(lines[i+1]);
  return sep.length>0&&sep.every(s=>/^:?-+:?$/.test(s))&&cells(lines[i]).length===sep.length;
}

function blocks(lines:string[],live:boolean,depth=0):React.ReactNode[]{
  const out:React.ReactNode[]=[];
  if(depth>=12)return [<p key="text">{lines.join("\n")}</p>];
  const last=(i:number)=>live&&i===lines.length;
  let i=0;
  while(i<lines.length){
    const k=i,line=lines[i++].trim();
    if(!line)continue;
    const opening=line.match(fence);
    if(opening){
      const body=[],marker=opening[1];
      const end=new RegExp("^"+marker[0]+"{"+marker.length+",}\\s*$");
      while(i<lines.length&&!end.test(lines[i].trimStart()))body.push(lines[i++]);
      if(i<lines.length)i++;
      out.push(<CodeBlock key={k} lang={opening[2].trim()} text={body.join("\n")}/>);
      continue;
    }
    const head=line.match(heading);
    if(head){
      const H=head[1].length<=2?"h3":"h4";
      out.push(<H key={k}>{inline(head[2].replace(/\s+#+$/,""),last(i))}</H>);continue;
    }
    if(rule.test(line)){out.push(<hr key={k}/>);continue}
    if(tableAt(lines,k)){
      const columns=cells(line),rows:string[][]=[];
      const styles=cells(lines[i++]).map(s=>({textAlign:s.endsWith(":")?s.startsWith(":")?"center":"right":"left"}));
      while(i<lines.length&&lines[i].includes("|"))rows.push(cells(lines[i++]));
      out.push(<div className="md-scroll" key={k}><table>
        <thead><tr>{columns.map((c,j)=><th key={j} scope="col" style={styles[j]}>{inline(c)}</th>)}</tr></thead>
        <tbody>{rows.map((r,n)=><tr key={n}>{columns.map((_,j)=><td key={j} style={styles[j]}>{inline(r[j]||"",last(i)&&n===rows.length-1&&j===r.length-1)}</td>)}</tr>)}</tbody>
      </table></div>);continue;
    }
    if(line.startsWith(">")){
      const quote=[line.slice(1).trimStart()];
      while(i<lines.length&&/^\s*>/.test(lines[i]))quote.push(lines[i++].replace(/^\s*> ?/,""));
      out.push(<blockquote key={k}>{blocks(quote,last(i),depth+1)}</blockquote>);continue;
    }
    const first=lines[k].match(bullet);
    if(first){
      const List=first[2]?"ol":"ul",items=[];
      i=k;
      while(i<lines.length){
        const item=lines[i].match(bullet);
        if(!item||item[1]!==first[1]||!!item[2]!==!!first[2])break;
        const pos=i++,content=[item[3]];
        const width=item[0].length-item[3].length;
        while(i<lines.length){
          if(!lines[i].trim()){
            if(lines[i+1]?.match(bullet)||/^ +\S/.test(lines[i+1]||"")){content.push("");i++;continue}
            break;
          }
          const indent=lines[i].search(/\S/);
          if(indent<=first[1].length)break;
          content.push(lines[i++].slice(Math.min(indent,width)));
        }
        items.push(<li key={pos}>{blocks(content,last(i),depth+1)}</li>);
      }
      out.push(<List key={k} start={first[2]?Number(first[2]):undefined}>{items}</List>);continue;
    }
    const para=[line];
    while(i<lines.length){
      const next=lines[i].trim();
      if(!next||heading.test(next)||rule.test(next)||fence.test(next)||next.startsWith(">")||bullet.test(next)||tableAt(lines,i))break;
      para.push(next);i++;
    }
    out.push(<p key={k}>{inline(para.join("\n"),last(i))}</p>);
  }
  return out;
}

export const Markdown=memo(function Markdown({text,streaming=false}:{text:string,streaming?:boolean}){
  return <div className="md" lang="zh-CN">{blocks(text.replace(/\r\n?/g,"\n").split("\n"),streaming)}</div>;
});
