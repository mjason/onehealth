// Only published ES modules enter the next conversation turn. The loader never
// resolves filesystem paths, and a fresh instance belongs to each evaluation.
use anyhow::{Result, ensure};
use boa_engine::{
    Context, JsNativeError, JsResult, Module, Source,
    module::{ModuleLoader, ModuleRequest, Referrer},
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};

#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    description: String,
    source: String,
    version: u64,
    exports: Vec<String>,
    test: String,
    updated: String,
    uses: u64,
    last_used: Option<String>,
}
pub type Registry = BTreeMap<String, Entry>;
// Extract exported function signatures from ESM source so callers can see
// parameter order and defaults even when a module lacks JSDoc comments.
pub fn signatures(source: &str) -> Vec<String> {
    use oxc::{
        allocator::Allocator,
        ast::ast::{BindingPattern, Declaration, Expression, Statement},
        parser::Parser,
        span::SourceType,
    };
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, source, SourceType::mjs()).parse();
    let format_params = |start: u32, end: u32| -> String {
        let raw = source
            .get(start as usize..end as usize)
            .unwrap_or("")
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        let wrapped = if raw.starts_with('(') && raw.ends_with(')') {
            raw
        } else {
            format!("({raw})")
        };
        if wrapped.chars().count() > 100 {
            format!("{}…)", wrapped.chars().take(98).collect::<String>())
        } else {
            wrapped
        }
    };
    let mut out = Vec::new();
    for stmt in &parsed.program.body {
        let Statement::ExportDeclaration(export) = stmt else {
            continue;
        };
        match &export.declaration {
            Declaration::FunctionDeclaration(f) => {
                if let Some(id) = &f.id {
                    out.push(format!(
                        "{}{}",
                        id.name,
                        format_params(f.params.span.start, f.params.span.end)
                    ));
                }
            }
            Declaration::VariableDeclaration(var) => {
                for decl in &var.declarations {
                    let BindingPattern::BindingIdentifier(id) = &decl.id else {
                        continue;
                    };
                    let params = match &decl.init {
                        Some(Expression::ArrowFunctionExpression(f)) => {
                            Some(format_params(f.params.span.start, f.params.span.end))
                        }
                        Some(Expression::FunctionExpression(f)) => {
                            Some(format_params(f.params.span.start, f.params.span.end))
                        }
                        _ => None,
                    };
                    if let Some(p) = params {
                        out.push(format!("{}{}", id.name, p));
                    }
                }
            }
            _ => {}
        }
    }
    out
}

// Lightweight catalog injected into turn metadata so the assistant immediately
// knows what saved modules exist without a blind index lookup.
pub fn catalog(reg: &Registry) -> Value {
    if reg.is_empty() {
        return json!([]);
    }
    if reg.len() <= 16 {
        let detailed: Vec<Value> = reg
            .iter()
            .map(|(name, e)| {
                let sigs = signatures(&e.source);
                let mut item = json!({
                    "name": name,
                    "path": format!("./{name}.js"),
                    "description": e.description,
                });
                if !sigs.is_empty() {
                    item["functions"] = json!(sigs);
                } else {
                    item["exports"] = json!(e.exports);
                }
                item
            })
            .collect();
        let v = Value::Array(detailed);
        if v.to_string().len() <= 2400 {
            return v;
        }
    }
    if reg.len() <= 40 {
        let compact: Vec<Value> = reg
            .iter()
            .map(|(name, e)| {
                json!({
                    "name": name,
                    "path": format!("./{name}.js"),
                    "description": e.description.chars().take(80).collect::<String>(),
                })
            })
            .collect();
        return Value::Array(compact);
    }
    json!({
        "count": reg.len(),
        "names": reg.keys().collect::<Vec<_>>(),
        "index": "./index.js"
    })
}

// A derived file, never a second source of truth. A lookup cannot evaluate
// module initializers. Each import is deferred until the caller selects it.
pub fn index_js(modules: &Value) -> String {
    let mut index = String::from(
        "/** @module index\n * 代码库目录。按需调用条目的 load() 加载模块。\n */\nexport const modules = [\n",
    );
    for (name, m) in modules.as_object().into_iter().flatten() {
        let Some(source) = m["source"].as_str() else {
            continue;
        };
        let docs = source
            .split("/**")
            .skip(1)
            .filter_map(|s| s.split_once("*/").map(|(body, _)| body))
            .flat_map(str::lines)
            .map(|line| line.trim().trim_start_matches('*').trim())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        let sigs = signatures(source);
        let item = json!({"name":name,"path":format!("./{name}.js"),"version":m["version"],
            "description":m["description"],"exports":m["exports"],"signatures":sigs,"jsdoc":docs});
        let mut row = item.to_string();
        row.pop(); // append a lazy function to the serialized metadata object
        index.push_str(&format!(
            "  {row}, \"load\": () => import({})}},\n",
            item["path"]
        ));
    }
    index.push_str("];\nexport default modules;\n");
    index
}
pub fn record(reg: &mut Registry, imports: &[String]) {
    for path in imports {
        if let Some(e) = path.strip_prefix("lib/").and_then(|n| reg.get_mut(n)) {
            e.uses += 1;
            e.last_used = Some(chrono::Utc::now().to_rfc3339());
        }
    }
}

#[derive(Deserialize)]
pub struct Proposal {
    pub name: String,
    description: String,
    pub source: String,
    #[serde(default)]
    version: u64,
}
impl Proposal {
    pub fn parse(args: &Value, reg: &Registry) -> Result<Self> {
        let p: Self = serde_json::from_value(args["module"].clone())?;
        ensure!(
            args.as_object()
                .unwrap()
                .keys()
                .all(|k| matches!(k.as_str(), "module" | "code")),
            "发布时只传 module 和 code"
        );
        ensure!(
            (1..=48).contains(&p.name.len())
                && p.name.starts_with(|c: char| c.is_ascii_lowercase())
                && p.name.bytes().all(|b| b.is_ascii_lowercase()
                    || b.is_ascii_digit()
                    || matches!(b, b'-' | b'_')),
            "模块名应以小写字母开头，仅用小写字母、数字、短横线和下划线"
        );
        ensure!(
            !p.description.trim().is_empty()
                && p.description.chars().count() <= 160
                && (1..=12000).contains(&p.source.len()),
            "请提供简短用途与完整模块源码"
        );
        ensure!(
            p.name != "index" && p.name != "guides",
            "index.js 和 guides.js 是系统内置入口，请换一个模块名"
        );
        let old = reg.get(&p.name);

        let current = old.map_or(0, |e| e.version);
        ensure!(
            p.version == current || (old.is_none() && p.version == 1),
            "当前版本为 {current}，请先检查已有源码"
        );
        Ok(p)
    }
    pub fn verification(&self, code: &str) -> String {
        format!(
            r#"import * as api from "./{}.js";
const names=Object.keys(api).filter(k=>typeof api[k]==="function");
let invoked=false;
const lib=Object.fromEntries(names.map(k=>[k,(...a)=>{{invoked=true;return api[k](...a)}}]));
if(!names.length) throw Error("请导出可调用的函数");
const passed=await(async function(){{
{code}
}})();
if(!invoked||passed!==true)throw Error("未保存。test 必须调用 lib.函数名(示例参数) 并返回布尔 true，例如 return lib.double(2)===4;");
export default names;"#,
            self.name
        )
    }
    pub fn publish(self, reg: &mut Registry, code: &str, verified: Value) -> Result<Value> {
        if let Some(error) = verified["error"].as_str() {
            anyhow::bail!("{error}")
        }
        let exports: Vec<String> = serde_json::from_value(verified)?;
        ensure!(
            !exports.is_empty() && exports.len() <= 32 && exports.iter().all(|k| k.len() <= 80),
            "请导出 1 至 32 个简短命名的函数"
        );
        let old = reg.get(&self.name);
        ensure!(
            old.is_none_or(|e| e.exports.iter().all(|k| exports.contains(k))),
            "更新须保留原有导出函数，如需更改接口请另起模块名"
        );
        let e = Entry {
            description: self.description,
            source: self.source,
            version: self.version + 1,
            exports,
            test: code.into(),
            updated: chrono::Utc::now().to_rfc3339(),
            uses: old.map_or(0, |e| e.uses),
            last_used: old.and_then(|e| e.last_used.clone()),
        };
        let result =
            json!({"saved":format!("lib/{}",self.name),"version":e.version,"exports":e.exports});
        reg.insert(self.name, e);
        Ok(result)
    }
}

// The worker can only propose a module. The parent tests it separately
// without the user's records and commits it with the completed exchange.
pub const BRIDGE: &str = r#"
    const require=name=>{
        if(name==="fs"||name==="node:fs")return globalThis.fs;
        if(name==="fs/promises"||name==="node:fs/promises")return globalThis.fs.promises;
        throw Error("require 仅支持只读 fs");
    };
    let staged;
    const library=Object.freeze({save(module){
        if (staged) throw Error('一次只能提交一个模块');
        if (!module || typeof module !== 'object') throw Error('需要模块定义');
        staged=JSON.stringify(module);
        return {pending:true};
    }});
    // Accept the nested call shape emitted by some models. No recursive eval.
    const code_eval=({module})=>library.save(module);
"#;

pub fn publication_request(question: &str) -> bool {
    let q = question.to_lowercase();
    ["模块", "可复用", "代码库", "入库", "module"]
        .iter()
        .any(|k| q.contains(k))
        && [
            "创建", "生成", "保存", "发布", "封装", "做成", "写", "变成", "入库", "更新", "改进",
            "save", "create", "publish",
        ]
        .iter()
        .any(|k| q.contains(k))
}

pub fn unconfirmed(text: &str) -> bool {
    let module_terms = ["模块", "代码库", "可复用", "lib/", "module", "入库"];
    let save_terms = [
        "已保存",
        "已创建",
        "已发布",
        "已写入",
        "已存入",
        "已入库",
        "已更新",
        "已将",
        "已把",
        "保存成功",
        "创建成功",
        "保存好了",
        "发布成功",
        "saved",
        "published",
    ];
    text.split(['\n', '。', '！', '!', '；', ';']).any(|seg| {
        let t = seg.to_lowercase();
        module_terms.iter().any(|k| t.contains(k)) && save_terms.iter().any(|k| t.contains(k))
    })
}

#[derive(Default)]
pub struct Loader {
    files: BTreeMap<String, String>,
    loaded: RefCell<BTreeMap<String, Module>>,
}
impl Loader {
    pub fn new(data: &Value) -> Rc<Self> {
        let modules = &data["modules"];
        let mut files: BTreeMap<_, _> = modules
            .as_object()
            .into_iter()
            .flatten()
            .filter_map(|(name, e)| Some((format!("{name}.js"), e["source"].as_str()?.to_owned())))
            .collect();
        files.insert("index.js".into(), index_js(modules));
        Rc::new(Self {
            files,
            ..Default::default()
        })
    }
    pub fn install(&self, ctx: &mut Context) -> JsResult<()> {
        use boa_engine::{JsValue, js_string, property::Attribute};
        let factory = ctx.eval(Source::from_bytes(include_str!("library-fs.js")))?;
        let files = JsValue::from_json(&json!(self.files), ctx)?;
        let guides = JsValue::from_json(&json!(crate::guides::files()), ctx)?;
        let fs = factory.as_callable().expect("fs factory").call(
            &JsValue::undefined(),
            &[files, guides],
            ctx,
        )?;
        ctx.register_global_property(js_string!("fs"), fs, Attribute::empty())
    }
    pub fn imports(&self) -> Vec<String> {
        self.loaded
            .borrow()
            .keys()
            .filter_map(|file| {
                if matches!(
                    file.as_str(),
                    "index.js" | "guides.js" | "node:fs" | "node:fs/promises"
                ) {
                    return None;
                }
                file.strip_suffix(".js").map(|name| format!("lib/{name}"))
            })
            .collect()
    }
}
impl ModuleLoader for Loader {
    async fn load_imported_module(
        self: Rc<Self>,
        _: Referrer,
        request: ModuleRequest,
        ctx: &RefCell<&mut Context>,
    ) -> JsResult<Module> {
        let path = request.specifier().to_std_string_escaped();
        let guides_src;
        let (file, src) = match path.as_str() {
            "node:fs" | "fs" => (
                "node:fs".into(),
                "export default fs; export const {readFileSync,existsSync,statSync,readdirSync,readFile,readdir,stat,promises}=fs;",
            ),
            "node:fs/promises" | "fs/promises" => (
                "node:fs/promises".into(),
                "export default fs.promises; export const {readFile,readdir,stat}=fs.promises;",
            ),
            "guides" | "guides.js" | "./guides.js" | "./guides" => {
                guides_src = crate::guides::module_js();
                ("guides.js".into(), guides_src.as_str())
            }
            _ => {
                let name = path
                    .strip_prefix("lib/")
                    .or_else(|| path.strip_prefix("./"))
                    .unwrap_or(&path);
                let file = if name.ends_with(".js") {
                    name.to_owned()
                } else {
                    format!("{name}.js")
                };
                let source = self.files.get(&file).ok_or_else(|| {
                    JsNativeError::typ().with_message(format!("代码库没有模块 {path}"))
                })?;
                (file, source.as_str())
            }
        };
        if let Some(m) = self.loaded.borrow().get(&file) {
            return Ok(m.clone());
        }
        let m = Module::parse(Source::from_bytes(src), None, &mut ctx.borrow_mut())?;
        self.loaded.borrow_mut().insert(file, m.clone());
        Ok(m)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::eval;
    #[test]
    fn regex_index_defers_execution_and_tracks_only_real_imports() {
        let mut data = json!({"modules":{}});
        for i in 0..100 {
            data["modules"][format!("unused-{i}")] =
                json!({"source":"throw Error('must not execute')","version":1,"exports":["other"]});
        }
        data["modules"]["pace"] = json!({"source":"/** 每公里配速\n * @returns {number} 秒 */\nexport const pace=(km,s)=>s/km","version":2,"exports":["pace"],"description":"含引号 \" 和换行\n"});
        let loader = Loader::new(&data);
        let result=eval::execute_in(&data,r#"
            const {modules}=await import("index.js");
            const match=modules.find(m=>/每公里配速/u.test(m.jsdoc));
            const m=await match.load();
            const alias=await import('lib/pace');
            return [modules.length,match.version,m.pace(5,1680),alias===m,match.jsdoc.includes('@returns')];
        "#,Some(0),loader.clone(), &mut None).unwrap();
        assert_eq!(result, json!([101, 2, 336, true, true]));
        assert_eq!(loader.imports(), vec!["lib/pace"]);
    }
    #[test]
    fn fs_is_a_read_only_module_snapshot() {
        let data = json!({"modules":{"demo":{"source":"// 测试\nexport const ok=true","test":"secret"}},"daily":{"private":123}});
        let result=eval::execute(&data,r#"
            const node=await import("node:fs"), promise=await import("fs/promises");
            const code=await promise.readFile("./demo.js","utf-8");
            const copy=await new Promise((resolve,reject)=>node.readFile("lib/demo.js","utf8",(err,s)=>err?reject(err):resolve(s)));
            const blocked=["../demo.js","/demo.js","file:///demo.js","lib/../demo.js",".env","daily","conversation.json","constructor","demo.js\0"];
            for(const path of blocked){
                if(fs.existsSync(path))throw Error(path);
                try{await promise.readFile(path);return false}catch{}
            }
            const idx=node.readFileSync("index.js","utf8");
            return [node.readdirSync("."),fs.statSync("demo.js").isFile(),code===copy,
                fs.readFileSync("demo.js").toString()===code,idx.includes("secret"),idx.includes("private"),
                typeof node.writeFileSync,typeof promise.unlink,typeof fs.promises.rename];
        "#).unwrap();
        assert_eq!(
            result,
            json!([
                ["demo.js", "index.js"],
                true,
                true,
                true,
                false,
                false,
                "undefined",
                "undefined",
                "undefined"
            ])
        );
        assert!(eval::execute(&data, "return await import('node:child_process')").is_err());
    }
    #[test]
    fn published_module_survives_reload_and_composes_with_live_data() {
        let mut registry = Registry::new();
        let args = json!({"module":{"name":"scale","source":"export const double=x=>x*2","description":"两倍"}});
        let proposal = Proposal::parse(&args, &registry).unwrap();
        let test = "return lib.double(3)===6 && lib.double(0)===0";
        let fixture = json!({"modules":{"scale":args["module"]}});
        assert!(eval::execute(&fixture, &proposal.verification("return true")).is_err());
        assert!(
            eval::execute(&fixture, &proposal.verification("return lib.double(3)===2")).is_err()
        );
        let checked = eval::execute(&fixture, &proposal.verification(test)).unwrap();
        proposal.publish(&mut registry, test, checked).unwrap();
        let mut reg: Registry =
            serde_json::from_slice(&serde_json::to_vec(&registry).unwrap()).unwrap();
        assert!(Proposal::parse(&args, &reg).is_err());
        let mut next = args.clone();
        next["module"]["version"] = json!(1);
        assert!(
            Proposal::parse(&next, &reg)
                .unwrap()
                .publish(&mut reg, test, json!(["other"]))
                .is_err()
        );
        assert_eq!(reg["scale"].version, 1);
        for sample in [3, 7] {
            let mut data = json!({"modules":reg,"value":sample});
            data["modules"]["demo"] = json!({"source":"import {double} from 'lib/scale';export const calc=()=>double(data.value)"});
            let result =
                eval::execute(&data, "const {calc}=await import('lib/demo');return calc()")
                    .unwrap();
            assert_eq!(result, json!(2 * sample));
        }
        assert!(eval::execute(&fixture, "return await import('lib/missing')").is_err());
        record(&mut reg, &["lib/scale".to_owned()]);
        assert_eq!(reg["scale"].uses, 1);
        assert!(reg["scale"].last_used.is_some());
    }
    #[test]
    fn signatures_and_catalog_expose_function_params_without_jsdoc() {
        let src = r#"
export const DEFAULT = [1, 2];
export function median(a) { return a[0]; }
export function zonesForDay(series, maxHr, days = 7) { return { series, maxHr, days }; }
export const pace = (km, sec) => sec / km;
export const inc = x => x + 1;
"#;
        assert_eq!(
            signatures(src),
            vec![
                "median(a)",
                "zonesForDay(series, maxHr, days = 7)",
                "pace(km, sec)",
                "inc(x)"
            ]
        );
        let mut reg = Registry::new();
        assert_eq!(catalog(&reg), json!([]));
        reg.insert(
            "hr_zones".into(),
            Entry {
                description: "心率分区计算".into(),
                source: src.into(),
                version: 1,
                exports: vec!["median".into(), "zonesForDay".into()],
                test: "return true".into(),
                updated: "2026-12-20T00:00:00Z".into(),
                uses: 0,
                last_used: None,
            },
        );
        let cat = catalog(&reg);
        assert_eq!(cat[0]["name"], "hr_zones");
        assert_eq!(cat[0]["path"], "./hr_zones.js");
        assert_eq!(cat[0]["functions"][1], "zonesForDay(series, maxHr, days = 7)");
        let idx = index_js(&json!(reg));
        assert!(idx.contains("zonesForDay(series, maxHr, days = 7)"));
    }
    #[test]
    fn built_in_guides_are_readable_without_polluting_module_imports() {
        let data = json!({"modules":{}});
        let loader = Loader::new(&data);
        let result = eval::execute_in(
            &data,
            r#"
            import fs from "node:fs";
            import { guides, readGuide, searchGuides, exerciseDemo, exerciseDemos } from "./guides.js";
            const list = fs.readdirSync("guides");
            const viaFs = fs.readFileSync("guides/resistance-plyo-speed.md", "utf8");
            const viaHelper = readGuide("resistance-plyo-speed");
            const viaItem = guides.find(g => g.id === "recovery-readiness-load").read();
            const search = searchGuides(/2-for-2|工休比/);
            const demo = exerciseDemo("保加利亚分腿蹲");
            const custom = exerciseDemos(["单腿 RDL", "土耳其起立", "硬拉", "屈膝提踵"]);
            let blocked = false;
            try { fs.readFileSync("guides/../index.js", "utf8"); } catch { blocked = true; }
            export default [
                list.length === 8,
                fs.statSync("guides").isDirectory(),
                viaFs === viaHelper && viaFs.includes("2-for-2"),
                viaItem.includes("10 分钟热身检验法"),
                search.length >= 2,
                demo.curated && demo.youtube.startsWith("https://www.youtube.com/results?search_query=Bulgarian"),
                custom[0].curated && !custom[1].curated && !custom[2].curated && custom[3].name === "屈膝提踵",
                blocked
            ];
            "#,
            Some(0),
            loader.clone(),
            &mut None,
        )
        .unwrap();
        assert_eq!(result, json!([true, true, true, true, true, true, true, true]));
        assert!(loader.imports().is_empty());
    }
}
