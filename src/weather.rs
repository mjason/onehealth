use super::*;
use std::time::Instant;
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
pub async fn forecast(
    State(s): State<Shared>,
    Json(p): Json<Position>,
) -> Result<Json<Value>, Code> {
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
    let data = json!({"current":c,"hourly":h,"units":"当地时间，°C，湿度和降水概率 %，降水 mm，风速和阵风 km/h，天气代码 WMO"});
    let mut cache = s.weather.lock().await;
    cache.retain(|_, (at, _)| at.elapsed() < TTL);
    if cache.len() >= 64 {
        return Err(Code::TOO_MANY_REQUESTS);
    }
    let id = service::random();
    cache.insert(id.clone(), (Instant::now(), data.clone()));
    Ok(Json(json!({"id":id,"current":c,"hourly":h})))
}
