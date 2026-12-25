// Built-in read-only NSCA-CSCS & ACSM sports science and health coaching library.
// Embedded at compile time and exposed progressively inside code_eval via fs ("guides/*.md")
// and ESM ("./guides.js").
use serde_json::json;
use std::collections::BTreeMap;

pub struct Guide {
    pub id: &'static str,
    pub file: &'static str,
    pub title: &'static str,
    pub summary: &'static str,
    pub content: &'static str,
}

pub const ALL: &[Guide] = &[
    Guide {
        id: "science-energy-adaptation",
        file: "science-energy-adaptation.md",
        title: "运动生理、生物能学与训练适应（NSCA-CSCS 科学基础）",
        summary: "三大能量系统与工休比、肌纤维大小原则、结缔组织适应、健康/竞技体适能、FOR/NFOR/OTS 过度训练分型与停训规律",
        content: include_str!("../resources/guides/science-energy-adaptation.md"),
    },
    Guide {
        id: "endurance-programming",
        file: "endurance-programming.md",
        title: "耐力跑课型、80-20 极化与周期进阶指南",
        summary: "五大课型参数、80-20 极化、周量推进与吸收周、5K/10K/半马全马周框架、赛前 Taper 与跑步机执行",
        content: include_str!("../resources/guides/endurance-programming.md"),
    },
    Guide {
        id: "resistance-plyo-speed",
        file: "resistance-plyo-speed.md",
        title: "NSCA 抗阻 7 步设计、增强式与速度训练指南",
        summary: "7 步设计流程、动作顺序、目标-负荷-组次-组休表、2-for-2 法则、跑者力量库、难易日排期、增强式着地次数与冲刺力学",
        content: include_str!("../resources/guides/resistance-plyo-speed.md"),
    },
    Guide {
        id: "technique-warmup-flexibility",
        file: "technique-warmup-flexibility.md",
        title: "核心动作技术纠错、RAMP 热身与柔韧性三法",
        summary: "深蹲/硬拉/推拉动作要点与代偿纠错、Valsalva 呼吸规范、外部提示法、RAMP 热身与动态/静态/PNF 拉伸",
        content: include_str!("../resources/guides/technique-warmup-flexibility.md"),
    },
    Guide {
        id: "testing-evaluation",
        file: "testing-evaluation.md",
        title: "NSCA 测试评估与周期复盘指南",
        summary: "NSCA 标准测试顺序、Epley 1RM 估算与 RPE/RIR、有氧解耦率/阈值测试、4-8 周趋势判定与按测试结果定处方",
        content: include_str!("../resources/guides/testing-evaluation.md"),
    },
    Guide {
        id: "recovery-readiness-load",
        file: "recovery-readiness-load.md",
        title: "恢复评估、负荷比（ACWR）与红黄绿灯决策指南",
        summary: "HRV/静息心率/睡眠/ACWR 三信号红黄绿灯、微疲劳黄灯微调、10 分钟热身检验法、热习服与热病三级警示",
        content: include_str!("../resources/guides/recovery-readiness-load.md"),
    },
    Guide {
        id: "illness-injury-referral",
        file: "illness-injury-referral.md",
        title: "生病、疼痛分级、安全复训与专业转介边界",
        summary: "颈部法则与发热红灯、疼痛交通灯 0-10 分级、分阶复训阶梯、NSCA 执业边界与医师/物理治疗师/营养师转介",
        content: include_str!("../resources/guides/illness-injury-referral.md"),
    },
    Guide {
        id: "nutrition-hydration-sleep",
        file: "nutrition-hydration-sleep.md",
        title: "NSCA 运动营养定量、水合补剂与睡眠修复指南",
        summary: "按 g/kg 碳水/蛋白/脂肪定量表、围训练期时间窗、水合 ml/kg 标准、减脂碳水周期化、RED-S、咖啡因/肌酸与睡眠实操",
        content: include_str!("../resources/guides/nutrition-hydration-sleep.md"),
    },
];

pub struct ExerciseDemo {
    pub name: &'static str,
    pub aliases: &'static [&'static str],
    pub english: &'static str,
    pub query: &'static str,
}

pub const EXERCISES: &[ExerciseDemo] = &[
    ExerciseDemo {
        name: "保加利亚分腿蹲",
        aliases: &["保加利亚", "分腿蹲", "箱式分腿蹲", "靠背分腿蹲", "bulgarian"],
        english: "Bulgarian Split Squat",
        query: "Bulgarian split squat proper form tutorial",
    },
    ExerciseDemo {
        name: "单腿罗马尼亚硬拉",
        aliases: &["单腿硬拉", "单腿RDL", "单腿 RDL", "SL-RDL", "罗马尼亚硬拉", "RDL"],
        english: "Single Leg Romanian Deadlift",
        query: "single leg Romanian deadlift proper form tutorial",
    },
    ExerciseDemo {
        name: "高脚杯深蹲",
        aliases: &["高脚杯", "哑铃深蹲", "徒手深蹲"],
        english: "Goblet Squat",
        query: "goblet squat proper form tutorial",
    },
    ExerciseDemo {
        name: "负重台阶上步",
        aliases: &["台阶上步", "上台阶", "step-up", "step up"],
        english: "Dumbbell Step Up",
        query: "dumbbell step up runners proper form",
    },
    ExerciseDemo {
        name: "单腿臀桥",
        aliases: &["臀桥", "桥式", "单腿桥"],
        english: "Single Leg Glute Bridge",
        query: "single leg glute bridge proper form tutorial",
    },
    ExerciseDemo {
        name: "直腿提踵",
        aliases: &["站姿提踵", "离心提踵", "直膝提踵", "单腿提踵"],
        english: "Eccentric Straight Knee Calf Raise",
        query: "eccentric calf raise runners Achilles proper form",
    },
    ExerciseDemo {
        name: "屈膝提踵",
        aliases: &["坐姿提踵", "比目鱼肌提踵"],
        english: "Bent Knee Soleus Calf Raise",
        query: "bent knee soleus calf raise runners form",
    },
    ExerciseDemo {
        name: "侧桥髋外展",
        aliases: &["侧桥", "侧平板", "髋外展", "蚌式", "侧卧蚌式"],
        english: "Side Plank Hip Abduction",
        query: "side plank hip abduction glute medius runners form",
    },
    ExerciseDemo {
        name: "死虫",
        aliases: &["死虫式", "dead bug"],
        english: "Dead Bug",
        query: "dead bug core exercise proper form tutorial",
    },
    ExerciseDemo {
        name: "鸟狗",
        aliases: &["鸟狗式", "bird dog"],
        english: "Bird Dog",
        query: "bird dog core stability exercise proper form",
    },
    ExerciseDemo {
        name: "单手农夫走",
        aliases: &["农夫走", "单侧农夫走", "suitcase carry", "farmer"],
        english: "Single Arm Suitcase Carry",
        query: "single arm suitcase carry core form tutorial",
    },
    ExerciseDemo {
        name: "跳箱",
        aliases: &["箱跳", "box jump"],
        english: "Box Jump",
        query: "box jump plyometric proper landing form",
    },
    ExerciseDemo {
        name: "跳深",
        aliases: &["depth jump"],
        english: "Depth Jump",
        query: "depth jump plyometrics proper technique",
    },
    ExerciseDemo {
        name: "大步跑",
        aliases: &["strides", "加速跑"],
        english: "Running Strides",
        query: "how to do running strides proper form",
    },
    ExerciseDemo {
        name: "A-skip",
        aliases: &["a-skip", "高抬腿", "跑姿分解"],
        english: "A-Skip Running Drill",
        query: "A skip running drill proper form tutorial",
    },
    ExerciseDemo {
        name: "世界最伟大拉伸",
        aliases: &["最伟大拉伸", "弓步转体", "行进弓步转体"],
        english: "World's Greatest Stretch",
        query: "world's greatest stretch dynamic warmup tutorial",
    },
    ExerciseDemo {
        name: "前后左右摆腿",
        aliases: &["摆腿", "动态摆腿", "leg swing"],
        english: "Dynamic Leg Swings",
        query: "dynamic leg swings runners warmup form",
    },
    ExerciseDemo {
        name: "弹力带侧步走",
        aliases: &["侧向走", "弹力带侧走", "怪兽走", "monster walk"],
        english: "Banded Lateral Monster Walk",
        query: "banded lateral walk glute medius activation form",
    },
    ExerciseDemo {
        name: "俯卧撑",
        aliases: &["push up", "push-up"],
        english: "Push Up",
        query: "push up proper form tutorial",
    },
    ExerciseDemo {
        name: "单臂哑铃划船",
        aliases: &["哑铃划船", "俯身划船", "单臂划船"],
        english: "Single Arm Dumbbell Row",
        query: "single arm dumbbell row proper form tutorial",
    },
    ExerciseDemo {
        name: "哑铃过头推举",
        aliases: &["过头推举", "肩推", "哑铃肩推"],
        english: "Dumbbell Overhead Press",
        query: "dumbbell overhead shoulder press proper form",
    },
    ExerciseDemo {
        name: "弓箭步蹲",
        aliases: &["弓步蹲", "箭步蹲", "逆向弓步", "lunge"],
        english: "Reverse Lunge",
        query: "dumbbell reverse lunge proper form tutorial",
    },
    ExerciseDemo {
        name: "立定跳远",
        aliases: &["standing broad jump", "broad jump"],
        english: "Standing Broad Jump",
        query: "standing broad jump test proper technique",
    },
    ExerciseDemo {
        name: "PNF 腘绳肌拉伸",
        aliases: &["PNF", "腘绳肌拉伸", "拉伸小腿", "髋屈肌拉伸"],
        english: "PNF Hamstring Stretch",
        query: "PNF hamstring stretch contract relax technique",
    },
];

pub fn youtube_search_url(query: &str) -> String {
    let mut encoded = String::new();
    for b in query.trim().bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                encoded.push(b as char);
            }
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{b:02X}")),
        }
    }
    format!("https://www.youtube.com/results?search_query={encoded}")
}

pub fn exercise_catalog() -> serde_json::Value {
    json!(
        EXERCISES
            .iter()
            .map(|e| json!({
                "name": e.name,
                "aliases": e.aliases,
                "english": e.english,
                "youtube": youtube_search_url(e.query),
            }))
            .collect::<Vec<_>>()
    )
}

pub fn lookup_exercise(raw: &str) -> serde_json::Value {
    let q = raw.trim();
    let ql = q.to_lowercase();
    if let Some(e) = EXERCISES.iter().find(|e| {
        let nl = e.name.to_lowercase();
        let el = e.english.to_lowercase();
        nl == ql
            || el == ql
            || ql.contains(&nl)
            || ql.contains(&el)
            || e.aliases.iter().any(|a| {
                let al = a.to_lowercase();
                al == ql || ql.contains(&al)
            })
    }) {
        return json!({
            "name": e.name,
            "english": e.english,
            "youtube": youtube_search_url(e.query),
            "curated": true,
        });
    }
    let fallback = format!("{q} exercise proper form tutorial");
    json!({
        "name": q,
        "english": q,
        "youtube": youtube_search_url(&fallback),
        "curated": false,
    })
}

pub fn files() -> BTreeMap<&'static str, &'static str> {
    ALL.iter().map(|g| (g.file, g.content)).collect()
}

pub fn module_js() -> String {
    let mut out = String::from(
        "/** @module guides\n * 内置只读 NSCA-CSCS & ACSM 运动科学与健康教练指南库。\n */\nexport const guides = [\n",
    );
    for g in ALL {
        let path = format!("guides/{}", g.file);
        let item = json!({
            "id": g.id,
            "path": path,
            "title": g.title,
            "summary": g.summary,
        });
        let mut row = item.to_string();
        row.pop();
        out.push_str(&format!(
            "  {row}, \"read\": () => fs.readFileSync({}, \"utf8\")}},\n",
            item["path"]
        ));
    }
    out.push_str(
        r#"];
export function readGuide(name) {
  const key = String(name || "").trim().replace(/^\.\/+/, "").replace(/^guides\//, "").replace(/\.md$/, "");
  const hit = guides.find(g => g.id === key);
  if (!hit) throw new Error("未找到指南: " + name);
  return hit.read();
}
export function searchGuides(pattern, limit = 12) {
  const re = pattern instanceof RegExp ? pattern : new RegExp(String(pattern), "i");
  const hits = [];
  for (const g of guides) {
    const lines = g.read().split("\n").filter(line => re.test(line));
    if (lines.length) hits.push({ id: g.id, title: g.title, matches: lines.slice(0, limit) });
  }
  return hits;
}
export const exercises = "#,
    );
    out.push_str(&exercise_catalog().to_string());
    out.push_str(
        r#";
export function exerciseDemo(name) {
  const q = String(name || "").trim();
  const ql = q.toLowerCase();
  const hit = exercises.find(e =>
    e.name.toLowerCase() === ql || e.english.toLowerCase() === ql ||
    ql.includes(e.name.toLowerCase()) || ql.includes(e.english.toLowerCase()) ||
    e.aliases.some(a => ql.includes(a.toLowerCase()))
  );
  if (hit) return { name: hit.name, english: hit.english, youtube: hit.youtube, curated: true };
  const enc = encodeURIComponent(q + " exercise proper form tutorial").replace(/%20/g, "+");
  return { name: q, english: q, youtube: "https://www.youtube.com/results?search_query=" + enc, curated: false };
}
export function exerciseDemos(names) {
  return (Array.isArray(names) ? names : [names]).map(exerciseDemo);
}
export default guides;
"#,
    );
    out
}
