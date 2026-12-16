use super::*;
use std::time::Instant;
#[derive(Deserialize)]
#[serde(untagged)]
pub enum Query {
    Place { place: String },
    Last { last: Position },
    Coordinates(Position),
}
#[derive(Deserialize)]
pub struct Position {
    latitude: f64,
    longitude: f64,
}
pub type Cache = tokio::sync::Mutex<std::collections::HashMap<String, (Instant, Value)>>;
const TTL: Duration = Duration::from_secs(1200);
pub async fn lookup(s: &Config, id: Option<&str>) -> Option<Value> {
    let id = id?;
    let cache = s.weather.lock().await;
    let (at, forecast) = cache.get(id)?;
    (at.elapsed() < TTL).then(|| forecast.clone())
}
pub fn tool() -> Value {
    json!({"type":"function","name":"weather","description":"按需查询 Open-Meteo 当前天气和逐小时预报。明确指定城市或地址时，传用户原文中的地名，优先只传城市名。未指定地点传空字符串，使用本轮本地天气。禁止用健康数据、轨迹猜地点。","parameters":{"type":"object","properties":{"place":{"type":"string","description":"城市或含市名的地址，本地填空字符串"}},"required":["place"],"additionalProperties":false}})
}

// Weather is city-level. Strip street and building details before geocoding.
fn city(raw: &str) -> Result<String, Code> {
    let raw = raw.trim();
    if raw.chars().count() > 160 {
        return Err(Code::BAD_REQUEST);
    }
    let mut city = if raw.contains('市') {
        let head = raw.split_once('市').unwrap().0;
        head.rsplit_once("自治区")
            .map_or(head, |(_, v)| v)
            .rsplit('省')
            .next()
            .unwrap_or(head)
    } else {
        raw.rsplit('省')
            .next()
            .unwrap_or(raw)
            .split(['区', '县', '路', '街', '号'])
            .next()
            .unwrap_or(raw)
    }
    .trim()
    .trim_start_matches("中国");
    for name in ["上海", "北京", "天津", "重庆"] {
        if raw.trim_start_matches("中国").starts_with(name) {
            return Ok(name.to_string());
        }
    }
    if raw.contains([',', '，']) {
        let fields = raw.split([',', '，']).map(str::trim).collect::<Vec<_>>();
        if fields[0].chars().any(|c| c.is_ascii_digit()) {
            city = fields[1];
        } else if !raw.contains('市') {
            city = fields[0];
        }
    }
    if !(2..=60).contains(&city.chars().count())
        || !city
            .chars()
            .all(|c| c.is_alphabetic() || " .-'·".contains(c))
    {
        return Err(Code::BAD_REQUEST);
    }
    Ok(city.to_owned())
}
async fn resolve(s: &Config, raw: &str) -> Result<(Position, String), Code> {
    let name = city(raw)?;
    let v: Value = s
        .http
        .get("https://geocoding-api.open-meteo.com/v1/search")
        .query(&[("name", name.as_str()), ("language", "zh"), ("count", "5")])
        .timeout(Duration::from_secs(6))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| Code::BAD_GATEWAY)?
        .json()
        .await
        .map_err(|_| Code::BAD_GATEWAY)?;
    let results = v["results"].as_array().ok_or(Code::NOT_FOUND)?;
    let r = results
        .iter()
        .find(|r| {
            r["name"]
                .as_str()
                .is_some_and(|n| n.trim_end_matches('市').eq_ignore_ascii_case(&name))
        })
        .or(results.first())
        .ok_or(Code::NOT_FOUND)?;
    let label = r["name"].as_str().ok_or(Code::NOT_FOUND)?;
    let label = format!("{} · {}", label, r["country"].as_str().unwrap_or_default());
    Ok((
        serde_json::from_value(r.clone()).map_err(|_| Code::BAD_GATEWAY)?,
        label,
    ))
}
pub async fn query(s: &Config, local: Option<&Value>, place: &str, question: &str) -> Value {
    let place = place.trim();
    if matches!(place, "" | "本地" | "这里" | "当前位置" | "当前所在地") {
        return local
            .cloned()
            .unwrap_or_else(|| json!({"error":"未获取到位置，请询问城市或含城市名的地址"}));
    }
    if !question.to_lowercase().contains(&place.to_lowercase()) {
        return json!({"error":"请使用本轮用户提供的地点原文"});
    }
    match resolve(s, place).await {
        Ok((position, label)) => load(s, position, &label)
            .await
            .unwrap_or_else(|_| json!({"error":"天气服务暂时不可用"})),
        Err(_) => json!({"error":"地点无法解析，请确认所在城市"}),
    }
}
// Approximate label only. Keep querying the forecast at the rounded GPS point.
fn nearby(p: &Position) -> Option<&'static str> {
    let scale = p.latitude.to_radians().cos();
    let mut best = 35.0_f64.powi(2);
    let mut label = None;
    for line in include_str!("../resources/cities.tsv").lines().skip(1) {
        let mut fields = line.split('\t');
        let latitude = fields.next()?.parse::<f64>().ok()?;
        let dy = (latitude - p.latitude) * 111.2;
        if dy * dy >= best {
            continue;
        }
        let longitude = fields.next()?.parse::<f64>().ok()?;
        let dx = (longitude - p.longitude) * 111.2 * scale;
        let distance = dx * dx + dy * dy;
        if distance < best {
            label = fields.next();
            best = distance;
        }
    }
    label
}
pub async fn forecast(State(s): State<Shared>, Json(q): Json<Query>) -> Result<Json<Value>, Code> {
    let source = match &q {
        Query::Last { .. } => "上次定位",
        Query::Coordinates(_) => "当前位置",
        Query::Place { .. } => "手动设置",
    };
    let (pos, label) = match q {
        Query::Place { place } => resolve(&s, &place).await?,
        Query::Last { last: p } | Query::Coordinates(p) => {
            let label = nearby(&p).map_or_else(|| source.to_owned(), |name| format!("{name}附近"));
            (p, label)
        }
    };
    let mut data = load(&s, pos, &label).await?;
    data["source"] = json!(source);
    let mut cache = s.weather.lock().await;
    cache.retain(|_, (at, _)| at.elapsed() < TTL);
    if cache.len() >= 64 {
        return Err(Code::TOO_MANY_REQUESTS);
    }
    let id = service::random();
    cache.insert(id.clone(), (Instant::now(), data.clone()));
    Ok(Json(
        json!({"id":id,"source":source,"current":data["current"],"hourly":data["hourly"],"place":label}),
    ))
}
async fn load(s: &Config, p: Position, label: &str) -> Result<Value, Code> {
    if !(-90.0..=90.0).contains(&p.latitude) || !(-180.0..=180.0).contains(&p.longitude) {
        return Err(Code::BAD_REQUEST);
    }
    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={:.1}&longitude={:.1}&timezone=auto&forecast_hours=8&current=temperature_2m,apparent_temperature,relative_humidity_2m,wind_speed_10m,wind_gusts_10m,precipitation,weather_code&hourly=temperature_2m,relative_humidity_2m,apparent_temperature,precipitation,precipitation_probability,wind_speed_10m,uv_index,weather_code",
        p.latitude, p.longitude
    );
    let v: Value = s
        .http
        .get(url)
        .timeout(Duration::from_secs(9))
        .send()
        .await
        .and_then(|r| r.error_for_status())
        .map_err(|_| Code::BAD_GATEWAY)?
        .json()
        .await
        .map_err(|_| Code::BAD_GATEWAY)?;
    let c = &v["current"];
    let h = &v["hourly"];
    if !c["temperature_2m"].is_number() || !c["time"].is_string() || !h["time"].is_array() {
        return Err(Code::BAD_GATEWAY);
    }
    let data = json!({"place":label,"current":c,"hourly":h,"units":"当地时间，°C，湿度和降水概率 %，降水 mm，风速和阵风 km/h，天气代码 WMO"});
    Ok(data)
}
#[test]
fn city_only() {
    assert_eq!(city("北京市海淀区中关村大街1号").unwrap(), "北京");
    assert_eq!(city("浙江省杭州市西湖区").unwrap(), "杭州");
    assert_eq!(city("上海").unwrap(), "上海");
    assert_eq!(city("10 Downing Street, London").unwrap(), "London");
    assert!(city("1234").is_err());
}

#[test]
fn nearby_is_approximate() {
    assert_eq!(
        nearby(&Position {
            latitude: 31.8,
            longitude: 117.2
        }),
        Some("合肥")
    );
    assert_eq!(
        nearby(&Position {
            latitude: 31.2,
            longitude: 121.5
        }),
        Some("上海")
    );
    assert_eq!(
        nearby(&Position {
            latitude: 0.,
            longitude: 0.
        }),
        None
    );
}
