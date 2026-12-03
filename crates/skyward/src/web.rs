//! Background HTTP/HTTPS workers for the desktop Weather and Browser apps.

use anyhow::{Context, Result, bail};
use skyward_net::http::{self, Servers};
use skyward_ui::app::{RawWebPage, resolve_href};
use std::io::Read;

/// Maximum bytes read from a single web page response so large binary files
/// cannot exhaust recovery RAM.
const MAX_BODY_BYTES: u64 = 256 * 1024;

/// Maximum HTTP redirect hops followed when loading a page.
const MAX_REDIRECTS: usize = 6;

const USER_AGENT: &str = "Mozilla/5.0 (Linux; Android 17; SkywardRecovery) AppleWebKit/537.36 Skyward/0.5.1";

pub struct WeatherEvent {
    pub city: usize,
    pub outcome: Result<String, String>,
}

pub struct BrowserEvent {
    pub id: u64,
    pub outcome: Result<RawWebPage, String>,
}

/// Start a background thread fetching Open-Meteo JSON for `(lat, lon)`.
pub fn start_weather(city: usize, lat: f64, lon: f64, servers: Servers) -> Result<skyward_sys::worker::Worker<WeatherEvent>> {
    skyward_sys::worker::Worker::start("weather", move |tell| {
        let url = format!(
            "https://api.open-meteo.com/v1/forecast?latitude={lat:.4}&longitude={lon:.4}&current=temperature_2m,apparent_temperature,relative_humidity_2m,weather_code,wind_speed_10m&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&forecast_days=5"
        );
        let outcome = fetch_weather_json(&url, servers).map_err(|e| format!("{e:#}"));
        tell.tell(WeatherEvent { city, outcome });
    })
}

fn fetch_weather_json(url: &str, servers: Servers) -> Result<String> {
    let agent = http::agent(servers);
    let mut resp = agent
        .get(url)
        .header("Accept", "application/json")
        .header("User-Agent", USER_AGENT)
        .call()
        .with_context(|| format!("request {url}"))?;
    let status = resp.status();
    let mut bytes = Vec::new();
    resp.body_mut()
        .as_reader()
        .take(MAX_BODY_BYTES)
        .read_to_end(&mut bytes)
        .context("read weather response")?;
    let text = String::from_utf8_lossy(&bytes).into_owned();
    if !status.is_success() {
        bail!("weather server answered {status}");
    }
    Ok(text)
}

/// Start a background thread fetching an HTTP/HTTPS web page for the browser.
pub fn start_browser(id: u64, url: String, servers: Servers) -> Result<skyward_sys::worker::Worker<BrowserEvent>> {
    skyward_sys::worker::Worker::start("browser", move |tell| {
        let outcome = fetch_page(&url, servers).map_err(|e| format!("{e:#}"));
        tell.tell(BrowserEvent { id, outcome });
    })
}

fn fetch_page(initial_url: &str, servers: Servers) -> Result<RawWebPage> {
    let agent = http::agent(servers);
    let mut current = initial_url.to_string();

    for _ in 0..=MAX_REDIRECTS {
        let mut resp = agent
            .get(&current)
            .header("Accept", "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5")
            .header("Accept-Language", "zh-CN,zh;q=0.9,en;q=0.8")
            .header("User-Agent", USER_AGENT)
            .config()
            .max_redirects(0)
            .build()
            .call()
            .with_context(|| format!("request {current}"))?;

        let status = resp.status();
        if status.is_redirection()
            && let Some(loc) = resp.headers().get(ureq::http::header::LOCATION).and_then(|v| v.to_str().ok())
            && let Some(next_url) = resolve_href(&current, loc)
        {
            current = next_url;
            continue;
        }

        let content_type = resp
            .headers()
            .get(ureq::http::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .to_string();

        let mut bytes = Vec::new();
        if status.as_u16() != 204 {
            resp.body_mut()
                .as_reader()
                .take(MAX_BODY_BYTES)
                .read_to_end(&mut bytes)
                .with_context(|| format!("read {current}"))?;
        }
        let body = String::from_utf8_lossy(&bytes).into_owned();
        return Ok(RawWebPage {
            final_url: current,
            status: status.as_u16(),
            content_type,
            body,
        });
    }

    bail!("too many redirects from {initial_url}")
}
