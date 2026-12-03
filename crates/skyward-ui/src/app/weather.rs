//! The weather app the desktop opens: a preset list of major cities, live
//! current readings and a five-day forecast fetched over HTTPS once WLAN is
//! connected, and a clear offline state that leads straight to WLAN when not.

use super::*;
use serde_json::Value;

/// One city the weather page offers, with the coordinates Open-Meteo reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WeatherCity {
    pub name: Text,
    pub lat: f64,
    pub lon: f64,
}

/// Preset cities shown on the city picker page.
pub const WEATHER_CITIES: [WeatherCity; 12] = [
    WeatherCity { name: tri("北京", "北京", "Beijing"), lat: 39.9042, lon: 116.4074 },
    WeatherCity { name: tri("上海", "上海", "Shanghai"), lat: 31.2304, lon: 121.4737 },
    WeatherCity { name: tri("广州", "廣州", "Guangzhou"), lat: 23.1291, lon: 113.2644 },
    WeatherCity { name: tri("深圳", "深圳", "Shenzhen"), lat: 22.5431, lon: 114.0579 },
    WeatherCity { name: tri("成都", "成都", "Chengdu"), lat: 30.5728, lon: 104.0668 },
    WeatherCity { name: tri("杭州", "杭州", "Hangzhou"), lat: 30.2741, lon: 120.1551 },
    WeatherCity { name: tri("武汉", "武漢", "Wuhan"), lat: 30.5928, lon: 114.3055 },
    WeatherCity { name: tri("西安", "西安", "Xi'an"), lat: 34.3416, lon: 108.9398 },
    WeatherCity { name: tri("重庆", "重慶", "Chongqing"), lat: 29.5630, lon: 106.5516 },
    WeatherCity { name: tri("南京", "南京", "Nanjing"), lat: 32.0603, lon: 118.7969 },
    WeatherCity { name: tri("香港", "香港", "Hong Kong"), lat: 22.3193, lon: 114.1694 },
    WeatherCity { name: tri("台北", "台北", "Taipei"), lat: 25.0330, lon: 121.5654 },
];

/// One day of the multi-day forecast.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherDay {
    /// ISO date (`YYYY-MM-DD`) or `MM-DD`.
    pub date: String,
    /// WMO weather interpretation code.
    pub code: u16,
    pub min_c: f32,
    pub max_c: f32,
}

/// Current conditions and multi-day forecast for the selected city.
#[derive(Clone, Debug, PartialEq)]
pub struct WeatherReading {
    pub temp_c: f32,
    pub feels_c: f32,
    pub humidity: u8,
    pub wind_kmh: f32,
    pub code: u16,
    pub days: Vec<WeatherDay>,
}

/// Where fetching the selected city's weather stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub enum WeatherStatus {
    #[default]
    Idle,
    Asking,
    Loaded(WeatherReading),
    Failed(String),
}

/// State kept for the weather app across openings.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WeatherState {
    pub city: usize,
    pub status: WeatherStatus,
}

impl WeatherState {
    pub fn current_city(&self) -> WeatherCity {
        WEATHER_CITIES[self.city.min(WEATHER_CITIES.len() - 1)]
    }
}

/// Words for a WMO weather code (`0..=99`).
pub fn condition_words(code: u16, l: Lang) -> &'static str {
    l.pick(match code {
        0 => tri("晴", "晴", "Clear"),
        1 => tri("晴间多云", "晴間多雲", "Mainly clear"),
        2 => tri("多云", "多雲", "Partly cloudy"),
        3 => tri("阴", "陰", "Overcast"),
        45 | 48 => tri("雾", "霧", "Fog"),
        51 | 53 | 55 => tri("毛毛雨", "毛毛雨", "Drizzle"),
        56 | 57 => tri("冻毛毛雨", "凍毛毛雨", "Freezing drizzle"),
        61 => tri("小雨", "小雨", "Light rain"),
        63 => tri("中雨", "中雨", "Moderate rain"),
        65 => tri("大雨", "大雨", "Heavy rain"),
        66 | 67 => tri("冻雨", "凍雨", "Freezing rain"),
        71 => tri("小雪", "小雪", "Light snow"),
        73 => tri("中雪", "中雪", "Moderate snow"),
        75 | 77 => tri("大雪", "大雪", "Heavy snow"),
        80..=82 => tri("阵雨", "陣雨", "Rain showers"),
        85 | 86 => tri("阵雪", "陣雪", "Snow showers"),
        95..=99 => tri("雷阵雨", "雷陣雨", "Thunderstorm"),
        _ => tri("多云", "多雲", "Cloudy"),
    })
}

/// Glyph drawn on the hero weather card for a WMO weather code.
pub fn condition_icon(code: u16) -> crate::icons::Icon {
    match code {
        0 | 1 => crate::icons::Icon::Sun,
        _ => crate::icons::Icon::Weather,
    }
}

/// Parse an Open-Meteo `v1/forecast` JSON response into [`WeatherReading`].
pub fn parse_open_meteo(body: &str) -> Result<WeatherReading, String> {
    let root: Value = serde_json::from_str(body).map_err(|e| format!("invalid weather JSON: {e}"))?;
    if let Some(reason) = root.get("reason").and_then(Value::as_str) {
        return Err(reason.to_string());
    }
    let cur = root.get("current").ok_or_else(|| "missing current weather".to_string())?;
    let f32_at = |obj: &Value, key: &str| -> Result<f32, String> {
        obj.get(key)
            .and_then(Value::as_f64)
            .map(|v| v as f32)
            .ok_or_else(|| format!("missing {key}"))
    };
    let temp_c = f32_at(cur, "temperature_2m")?;
    let feels_c = cur.get("apparent_temperature").and_then(Value::as_f64).map_or(temp_c, |v| v as f32);
    let humidity = cur
        .get("relative_humidity_2m")
        .and_then(Value::as_u64)
        .map_or(0, |v| v.min(100) as u8);
    let wind_kmh = cur.get("wind_speed_10m").and_then(Value::as_f64).map_or(0.0, |v| v as f32);
    let code = cur.get("weather_code").and_then(Value::as_u64).map_or(0, |v| v as u16);

    let mut days = Vec::new();
    if let Some(daily) = root.get("daily")
        && let Some(times) = daily.get("time").and_then(Value::as_array)
        && let Some(mins) = daily.get("temperature_2m_min").and_then(Value::as_array)
        && let Some(maxs) = daily.get("temperature_2m_max").and_then(Value::as_array)
    {
        let codes = daily.get("weather_code").and_then(Value::as_array);
        for k in 0..times.len().min(mins.len()).min(maxs.len()).min(7) {
            let Some(raw_date) = times[k].as_str() else { continue };
            let Some(min_c) = mins[k].as_f64().map(|v| v as f32) else { continue };
            let Some(max_c) = maxs[k].as_f64().map(|v| v as f32) else { continue };
            let day_code = codes
                .and_then(|arr| arr.get(k))
                .and_then(Value::as_u64)
                .map_or(code, |v| v as u16);
            let short = raw_date.get(5..).unwrap_or(raw_date).to_string();
            days.push(WeatherDay { date: short, code: day_code, min_c, max_c });
        }
    }

    Ok(WeatherReading { temp_c, feels_c, humidity, wind_kmh, code, days })
}

impl App {
    /// Start fetching the selected city's weather if online; when tapped by
    /// hand while offline, open WLAN (or tell the user if WLAN is absent).
    pub(super) fn request_weather(&mut self, manual: bool, now: u64) -> Vec<Effect> {
        if !self.state.online() {
            if manual {
                if self.state.offers(Screen::Wlan) {
                    self.open(Screen::Wlan);
                    return self.arrive_at(Screen::Wlan);
                }
                let msg = self.state.lang.among("请先连接无线网络", "請先連接無線網路", "Connect to WLAN first");
                self.say(msg, now);
            }
            return Vec::new();
        }
        let city_idx = self.state.weather.city.min(WEATHER_CITIES.len() - 1);
        let city = WEATHER_CITIES[city_idx];
        self.state.weather.status = WeatherStatus::Asking;
        self.refresh();
        vec![Effect::FetchWeather { city: city_idx, lat: city.lat, lon: city.lon }]
    }

    /// Receive the raw JSON response (or error) from the weather worker.
    pub fn weather_loaded(&mut self, city: usize, outcome: Result<String, String>) {
        if self.state.weather.city != city {
            return;
        }
        self.state.weather.status = match outcome.and_then(|json| parse_open_meteo(&json)) {
            Ok(reading) => WeatherStatus::Loaded(reading),
            Err(why) => WeatherStatus::Failed(why),
        };
        if self.screen() == Screen::Weather {
            self.refresh();
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    const SAMPLE_JSON: &str = r#"{
        "current": {
            "temperature_2m": 23.6,
            "apparent_temperature": 24.2,
            "relative_humidity_2m": 58,
            "wind_speed_10m": 11.4,
            "weather_code": 1
        },
        "daily": {
            "time": ["2026-05-01", "2026-05-02", "2026-05-03"],
            "weather_code": [1, 3, 61],
            "temperature_2m_max": [26.0, 24.5, 19.2],
            "temperature_2m_min": [15.1, 14.0, 12.8]
        }
    }"#;

    #[test]
    fn parses_open_meteo_current_and_daily_forecast() {
        let r = parse_open_meteo(SAMPLE_JSON).unwrap();
        assert!((r.temp_c - 23.6).abs() < 0.01);
        assert!((r.feels_c - 24.2).abs() < 0.01);
        assert_eq!(r.humidity, 58);
        assert_eq!(r.code, 1);
        assert_eq!(condition_words(r.code, Lang::Hans), "晴间多云");
        assert_eq!(r.days.len(), 3);
        assert_eq!(r.days[0].date, "05-01");
        assert_eq!(condition_words(r.days[2].code, Lang::Hans), "小雨");
        assert!(parse_open_meteo("{}").is_err());
    }

    #[test]
    fn desktop_opens_weather_switches_city_and_loads_live_forecast() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Desktop, W, H, PPD);
        let fx = tap(&mut app, &f, &i, Action::Open(Screen::Weather));
        assert!(fx.is_empty(), "offline opening does not stop or fetch");
        assert_eq!(app.screen(), Screen::Weather);

        // Open city picker from the top-right button and pick Shanghai (index 1).
        tap_button(&mut app, &f, &i, 0);
        assert_eq!(app.screen(), Screen::WeatherCity);
        tap(&mut app, &f, &i, Action::PickWeatherCity(1));
        assert_eq!(app.screen(), Screen::Weather);
        assert_eq!(app.state.weather.city, 1);

        // Connect WLAN and refresh live weather.
        app.set_wlan(connected("Skyward"));
        let fx = tap(&mut app, &f, &i, Action::RefreshWeather);
        assert_eq!(
            fx,
            vec![Effect::FetchWeather {
                city: 1,
                lat: WEATHER_CITIES[1].lat,
                lon: WEATHER_CITIES[1].lon,
            }]
        );
        assert_eq!(app.state.weather.status, WeatherStatus::Asking);

        app.weather_loaded(1, Ok(SAMPLE_JSON.to_string()));
        assert!(matches!(app.state.weather.status, WeatherStatus::Loaded(_)));
        let _ = app.frame(&f, &i);
        assert!(crate::pages::tile_of(&app.theme(), Screen::Weather).is_some());
    }
}
