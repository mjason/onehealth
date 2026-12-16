// Browser regression fixture. Serve this file alongside the compiled UI modules
// and call testMarkdown() from an empty test page with app.css loaded.
import {createRoot,jsx} from "./react.js";
import {Markdown} from "./Markdown.js";

export async function testMarkdown(){
  const host=document.createElement("div");
  host.className="answer-body";
  document.body.append(host);
  const root=createRoot(host);
  const one=selector=>host.querySelector(selector);
  const check=(ok,why)=>{if(!ok)throw new Error(why+" "+host.innerText.slice(0,100))};
  const render=async(text,streaming=false)=>{
    root.render(jsx(Markdown,{text,streaming}));
    await new Promise(done=>requestAnimationFrame(()=>requestAnimationFrame(done)));
  };
  const sentence="建议**「恢复」用 `hr_zones`。**然后*慢跑*，~~冲刺~~。";
  for(let i=1;i<=sentence.length;i++){
    await render(sentence.slice(0,i),true);
    check(!/[*`]|~~/.test(host.textContent),"stream delimiter at "+i);
  }
  const streamed=host.innerHTML;
  await render(sentence);
  check(host.innerHTML===streamed,"changed on completion");
  check(one("strong code")?.textContent==="hr_zones"&&one("em")&&one("del"),"nested marks");
  await render("1、**恢复**\n2、跑步\n3）拉伸\n\n1.25 公里");
  check(host.querySelectorAll("ol li").length===3&&one("ol li strong"),"Chinese list");
  await render("查看[**复盘**](https://ex",true);
  check(!one("a")&&one("strong")?.textContent==="复盘"&&host.textContent==="查看复盘","pending link");
  await render("**未结束");
  check(host.textContent==="**未结束","preserve literal unmatched input");
  await render("**（心率 *Z2*）**跑步，***重点***。 a_b_c \\*原文\\* ``x`y``");
  check(one("strong em")&&host.textContent==="（心率 Z2）跑步，重点。 a_b_c *原文* x`y","mixed CJK");
  await render("[**跑步**](https://example.org/a_(b))，见https://example.org/跑步。另见 [x](javascript:alert(1)) <img src=x>");
  check(one("a strong")&&host.querySelectorAll("a").length===2&&!one("img"),"safe links");
  check(one("a:last-of-type").getAttribute("href")==="https://example.org/跑步","CJK link boundary");
  await render("```js\nconst x = '**原文**';\n```");
  check(one("pre code")?.textContent==="const x = '**原文**';"&&!one("strong"),"fenced source");
  await render([
    "##跑步复盘",
    sentence,
    "1. **热身**",
    "   - 步行 5 分钟",
    "   - 慢跑 10 分钟",
    "2. **训练**",
    "   以轻松跑为主。",
    "",
    "| 指标 | 最近 7 天 | 单位 |",
    "| :--- | ---: | :---: |",
    "| 静息心率 | **68** | 次/分 |",
    "| 睡眠 | 7.2 | 小时 |",
    "| `a|b` | 2 | 项\\|次 |",
    "",
    "> **说明**：统计按当地时间计算。",
    "> 来源为 Apple Watch。",
  ].join("\n"));
  check(one("h3")&&host.querySelectorAll("ol>li").length===2&&host.querySelectorAll("ol ul li").length===2,"list nesting");
  check(one("td code")?.textContent==="a|b"&&one("tbody tr:last-child td:last-child")?.textContent==="项|次","table split");
  check(getComputedStyle(one("tbody td:nth-child(2)")).textAlign==="right"&&one("td strong"),"table align");
  check(host.querySelectorAll("blockquote").length===1,"merged quote");
  check(document.documentElement.scrollWidth<=innerWidth,"viewport overflow");
}
