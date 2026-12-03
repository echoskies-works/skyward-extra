//! The recovery's lightweight web browser: an address and search bar typed on
//! the on-screen keyboard, back/forward history, preset bookmarks, and an
//! HTML/plain-text reader that renders headings, paragraphs, code blocks and
//! clickable links fetched over HTTP and HTTPS.

use super::*;

/// One built-in bookmark shown on the browser's start page and address sheet.
pub struct Bookmark {
    pub title: Text,
    pub subtitle: &'static str,
    pub url: &'static str,
    pub icon: crate::icons::Icon,
    pub color: Rgba,
}

/// Built-in bookmarks for connectivity checks, project docs and web search.
pub const BOOKMARKS: [Bookmark; 4] = [
    Bookmark {
        title: tri("网络连通性检测", "網路連通性檢測", "Connectivity check"),
        subtitle: "connect.rom.miui.com/generate_204",
        url: "http://connect.rom.miui.com/generate_204",
        icon: crate::icons::Icon::Wlan,
        color: Rgba::rgb(0x34, 0x82, 0xff),
    },
    Bookmark {
        title: same("Skyward Extra"),
        subtitle: "github.com/echoskies-works/skyward-extra",
        url: "https://github.com/echoskies-works/skyward-extra",
        icon: crate::icons::Icon::Globe,
        color: Rgba::rgb(0x1f, 0xa8, 0xb8),
    },
    Bookmark {
        title: tri("必应搜索", "必應搜尋", "Bing Search"),
        subtitle: "cn.bing.com",
        url: "https://cn.bing.com",
        icon: crate::icons::Icon::Browser,
        color: Rgba::rgb(0x11, 0xb8, 0x81),
    },
    Bookmark {
        title: same("Example"),
        subtitle: "example.com",
        url: "https://example.com",
        icon: crate::icons::Icon::Log,
        color: Rgba::rgb(0x77, 0x67, 0xf9),
    },
];

/// A structured block extracted from an HTML or plain-text response.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DocBlock {
    Heading(String),
    Paragraph(String),
    Code(String),
}

/// A navigable hyperlink extracted from an HTML page.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebLink {
    pub label: String,
    pub url: String,
}

/// Parsed page ready for the browser screen to lay out.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WebPage {
    pub url: String,
    pub status: u16,
    pub title: String,
    pub blocks: Vec<DocBlock>,
    pub links: Vec<WebLink>,
}

/// Raw HTTP response handed back by the runtime's network worker.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RawWebPage {
    pub final_url: String,
    pub status: u16,
    pub content_type: String,
    pub body: String,
}

/// Current state of the browser viewport.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum BrowserStatus {
    #[default]
    Home,
    Loading(String),
    Loaded(WebPage),
    Failed {
        url: String,
        why: String,
    },
}

/// Persistent browser state kept across openings in [`State`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BrowserState {
    /// Text being edited on [`Screen::BrowserAddress`].
    pub input: String,
    /// Visited URLs in navigation order.
    pub history: Vec<String>,
    /// Current slot inside `history`, if any page has been visited.
    pub cursor: Option<usize>,
    /// What the viewport currently displays.
    pub status: BrowserStatus,
    /// Monotonic token so stale responses from superseded navigations are ignored.
    pub request_id: u64,
}

impl BrowserState {
    pub fn current_url(&self) -> Option<&str> {
        match &self.status {
            BrowserStatus::Home => None,
            BrowserStatus::Loading(url) | BrowserStatus::Failed { url, .. } => Some(url.as_str()),
            BrowserStatus::Loaded(page) => Some(page.url.as_str()),
        }
    }

    pub fn can_back(&self) -> bool {
        match (&self.status, self.cursor) {
            (BrowserStatus::Home, Some(_)) => true,
            (_, Some(c)) => c > 0,
            _ => false,
        }
    }

    pub fn can_forward(&self) -> bool {
        match (&self.status, self.cursor) {
            (BrowserStatus::Home, _) => false,
            (_, Some(c)) => c + 1 < self.history.len(),
            _ => false,
        }
    }
}

/// Turn user-typed text from the address bar into an HTTP/HTTPS URL, or a
/// web search URL when the text is a search phrase rather than a host.
pub fn normalize_input(raw: &str) -> Option<String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    if trimmed.starts_with("http://") || trimmed.starts_with("https://") {
        return Some(trimmed.to_string());
    }
    let looks_like_host = !trimmed.contains(char::is_whitespace)
        && (trimmed.contains('.')
            || trimmed.starts_with("localhost:")
            || trimmed == "localhost"
            || trimmed.starts_with("127.")
            || trimmed.starts_with("192.168.")
            || trimmed.starts_with("10."));
    if looks_like_host {
        let local = trimmed == "localhost"
            || trimmed.starts_with("localhost:")
            || trimmed.starts_with("127.")
            || trimmed.starts_with("192.168.")
            || trimmed.starts_with("10.");
        let scheme = if local { "http://" } else { "https://" };
        return Some(format!("{scheme}{trimmed}"));
    }
    Some(format!("https://cn.bing.com/search?q={}", percent_encode(trimmed)))
}

fn percent_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(b as char),
            b' ' => out.push('+'),
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

/// Resolve a link's `href` attribute relative to `base`.
pub fn resolve_href(base: &str, href: &str) -> Option<String> {
    let href = decode_entities(href);
    let href = href.trim();
    if href.is_empty() || href.starts_with('#') {
        return None;
    }
    let lower = href.to_ascii_lowercase();
    for blocked in ["javascript:", "mailto:", "tel:", "data:", "blob:"] {
        if lower.starts_with(blocked) {
            return None;
        }
    }
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(strip_fragment(href));
    }
    let (scheme, after_scheme) = base.split_once("://")?;
    let (host, base_path) = match after_scheme.find('/') {
        Some(idx) => (&after_scheme[..idx], &after_scheme[idx..]),
        None => (after_scheme, "/"),
    };
    if let Some(rest) = href.strip_prefix("//") {
        return Some(strip_fragment(&format!("{scheme}://{rest}")));
    }
    if href.starts_with('/') {
        return Some(strip_fragment(&format!("{scheme}://{host}{href}")));
    }
    let base_no_query = base_path.split(['?', '#']).next().unwrap_or("/");
    let dir = match base_no_query.rfind('/') {
        Some(idx) => &base_no_query[..=idx],
        None => "/",
    };
    Some(strip_fragment(&format!("{scheme}://{host}{dir}{href}")))
}

fn strip_fragment(url: &str) -> String {
    url.split('#').next().unwrap_or(url).to_string()
}

/// Parse an HTTP response into a reader-friendly [`WebPage`].
pub fn parse_document(raw: RawWebPage, l: Lang) -> WebPage {
    let url = raw.final_url;
    let status = raw.status;

    if status == 204 {
        let title = l.among("连接正常 (HTTP 204)", "連線正常 (HTTP 204)", "Connected (HTTP 204)").to_string();
        let note = l
            .among(
                "服务器返回 HTTP 204 No Content，当前无线网络已正常连通互联网，未检测到门户认证拦截。",
                "伺服器傳回 HTTP 204 No Content，目前無線網路已正常連通網際網路，未偵測到門戶認證攔截。",
                "The server answered HTTP 204 No Content: internet connectivity is up with no captive portal in the way.",
            )
            .to_string();
        return WebPage { url, status, title, blocks: vec![DocBlock::Paragraph(note)], links: Vec::new() };
    }

    let ct_lower = raw.content_type.to_ascii_lowercase();
    let trimmed = raw.body.trim_start();
    let is_html = ct_lower.contains("html")
        || trimmed.starts_with("<!")
        || trimmed.starts_with("<html")
        || trimmed.starts_with("<HTML")
        || trimmed.starts_with("<head")
        || trimmed.starts_with("<body");

    if !is_html {
        let title = host_of(&url).unwrap_or(url.as_str()).to_string();
        let mut blocks = Vec::new();
        for chunk in raw.body.split("\n\n") {
            let cleaned = chunk.trim();
            if !cleaned.is_empty() {
                blocks.push(DocBlock::Paragraph(truncate_chars(cleaned, 600)));
                if blocks.len() >= 24 {
                    break;
                }
            }
        }
        if blocks.is_empty() && !raw.body.trim().is_empty() {
            blocks.push(DocBlock::Paragraph(truncate_chars(raw.body.trim(), 1200)));
        }
        return WebPage { url, status, title, blocks, links: Vec::new() };
    }

    let no_comments = strip_between(&raw.body, "<!--", "-->");
    let title = extract_tag_text(&no_comments, "title")
        .map(|s| collapse_ws(&decode_entities(&s)))
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| host_of(&url).unwrap_or(url.as_str()).to_string());

    let mut cleaned = no_comments;
    for tag in ["script", "style", "svg", "noscript", "head", "template"] {
        cleaned = strip_element(&cleaned, tag);
    }

    let links = extract_links(&cleaned, &url);
    let blocks = extract_blocks(&cleaned);

    WebPage { url, status, title, blocks, links }
}

fn host_of(url: &str) -> Option<&str> {
    let rest = url.split_once("://")?.1;
    Some(rest.split(['/', '?', '#']).next().unwrap_or(rest))
}

fn truncate_chars(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max).collect();
    out.push('…');
    out
}

fn strip_between(input: &str, open: &str, close: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(start) = rest.find(open) {
        out.push_str(&rest[..start]);
        let after = &rest[start + open.len()..];
        match after.find(close) {
            Some(end) => rest = &after[end + close.len()..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn find_ascii_case(haystack: &str, needle: &str) -> Option<usize> {
    let nb = needle.as_bytes();
    if nb.is_empty() || haystack.len() < nb.len() {
        return None;
    }
    haystack
        .as_bytes()
        .windows(nb.len())
        .position(|w| w.eq_ignore_ascii_case(nb))
}

fn strip_element(input: &str, tag: &str) -> String {
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}");
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = find_ascii_case(rest, &open_pat) {
        let next_ch = rest.as_bytes().get(pos + open_pat.len()).copied();
        if !matches!(next_ch, Some(b'>' | b' ' | b'\t' | b'\r' | b'\n' | b'/')) {
            out.push_str(&rest[..pos + open_pat.len()]);
            rest = &rest[pos + open_pat.len()..];
            continue;
        }
        out.push_str(&rest[..pos]);
        let after_open = &rest[pos + open_pat.len()..];
        match find_ascii_case(after_open, &close_pat) {
            Some(end_pos) => {
                let tail = &after_open[end_pos + close_pat.len()..];
                rest = match tail.find('>') {
                    Some(gt) => &tail[gt + 1..],
                    None => "",
                };
            }
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

fn extract_tag_text(input: &str, tag: &str) -> Option<String> {
    let open_pat = format!("<{tag}");
    let close_pat = format!("</{tag}");
    let pos = find_ascii_case(input, &open_pat)?;
    let after = &input[pos + open_pat.len()..];
    let gt = after.find('>')?;
    let inner = &after[gt + 1..];
    let end = find_ascii_case(inner, &close_pat)?;
    Some(strip_tags(&inner[..end]))
}

fn strip_tags(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut in_tag = false;
    for ch in html.chars() {
        match ch {
            '<' => in_tag = true,
            '>' => in_tag = false,
            _ if !in_tag => out.push(ch),
            _ => {}
        }
    }
    out
}

fn extract_links(html: &str, base_url: &str) -> Vec<WebLink> {
    let mut links = Vec::new();
    let mut rest = html;
    while let Some(pos) = find_ascii_case(rest, "<a") {
        let next = rest.as_bytes().get(pos + 2).copied();
        if !matches!(next, Some(b' ' | b'\t' | b'\r' | b'\n' | b'>')) {
            rest = &rest[pos + 2..];
            continue;
        }
        let after = &rest[pos + 2..];
        let Some(gt) = after.find('>') else { break };
        let attrs = &after[..gt];
        let tail = &after[gt + 1..];
        let Some(end_a) = find_ascii_case(tail, "</a") else {
            rest = tail;
            continue;
        };
        if let Some(href) = extract_attr(attrs, "href")
            && let Some(resolved) = resolve_href(base_url, &href)
        {
            let label = collapse_ws(&decode_entities(&strip_tags(&tail[..end_a])));
            let label = if label.is_empty() { resolved.clone() } else { truncate_chars(&label, 80) };
            if !links.iter().any(|l: &WebLink| l.url == resolved) {
                links.push(WebLink { label, url: resolved });
                if links.len() >= 20 {
                    break;
                }
            }
        }
        rest = &tail[end_a..];
    }
    links
}

fn extract_attr(attrs: &str, name: &str) -> Option<String> {
    let mut rest = attrs;
    while let Some(pos) = find_ascii_case(rest, name) {
        let before_ok = pos == 0 || rest.as_bytes()[pos - 1].is_ascii_whitespace();
        let after = rest[pos + name.len()..].trim_start();
        if before_ok && let Some(val_start) = after.strip_prefix('=') {
            let val_start = val_start.trim_start();
            if let Some(quoted) = val_start.strip_prefix('"') {
                return Some(quoted.split('"').next().unwrap_or("").to_string());
            }
            if let Some(quoted) = val_start.strip_prefix('\'') {
                return Some(quoted.split('\'').next().unwrap_or("").to_string());
            }
            return Some(val_start.split_whitespace().next().unwrap_or("").to_string());
        }
        rest = &rest[pos + name.len()..];
    }
    None
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum BlockKind {
    Heading,
    Paragraph,
    ListItem,
    Code,
}

fn extract_blocks(html: &str) -> Vec<DocBlock> {
    let mut blocks = Vec::new();
    let mut buf = String::new();
    let mut kind = BlockKind::Paragraph;
    let mut in_pre = false;

    let flush = |blocks: &mut Vec<DocBlock>, buf: &mut String, kind: BlockKind| {
        if blocks.len() >= 28 {
            buf.clear();
            return;
        }
        let decoded = decode_entities(buf);
        buf.clear();
        let text = match kind {
            BlockKind::Code => decoded.trim().to_string(),
            _ => collapse_ws(&decoded),
        };
        if text.is_empty() {
            return;
        }
        let text = truncate_chars(&text, 520);
        let block = match kind {
            BlockKind::Heading => DocBlock::Heading(text),
            BlockKind::ListItem => DocBlock::Paragraph(format!("• {text}")),
            BlockKind::Code => DocBlock::Code(text),
            BlockKind::Paragraph => DocBlock::Paragraph(text),
        };
        if blocks.last() != Some(&block) {
            blocks.push(block);
        }
    };

    let mut chars = html.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '<' {
            let mut tag = String::new();
            for tc in chars.by_ref() {
                if tc == '>' {
                    break;
                }
                tag.push(tc);
            }
            let raw_name = tag.trim().trim_start_matches('/').split_whitespace().next().unwrap_or("");
            let name = raw_name.to_ascii_lowercase();
            let closing = tag.trim_start().starts_with('/');
            match name.as_str() {
                "br" => buf.push('\n'),
                "h1" | "h2" | "h3" | "h4" => {
                    flush(&mut blocks, &mut buf, kind);
                    kind = if closing { BlockKind::Paragraph } else { BlockKind::Heading };
                }
                "li" => {
                    flush(&mut blocks, &mut buf, kind);
                    kind = if closing { BlockKind::Paragraph } else { BlockKind::ListItem };
                }
                "pre" => {
                    flush(&mut blocks, &mut buf, kind);
                    in_pre = !closing;
                    kind = if in_pre { BlockKind::Code } else { BlockKind::Paragraph };
                }
                "p" | "div" | "section" | "article" | "header" | "footer" | "main" | "blockquote" | "tr" | "dt" | "dd" => {
                    flush(&mut blocks, &mut buf, kind);
                    if !in_pre {
                        kind = BlockKind::Paragraph;
                    }
                }
                _ => {}
            }
        } else {
            buf.push(ch);
        }
    }
    flush(&mut blocks, &mut buf, kind);
    blocks
}

fn collapse_ws(s: &str) -> String {
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn decode_entities(s: &str) -> String {
    if !s.contains('&') {
        return s.to_string();
    }
    let mut out = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(amp) = rest.find('&') {
        out.push_str(&rest[..amp]);
        let after = &rest[amp + 1..];
        if let Some(semi) = after.find(';')
            && semi <= 12
        {
            let ent = &after[..semi];
            let decoded = match ent {
                "amp" => Some('&'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                "quot" => Some('"'),
                "apos" | "#39" => Some('\''),
                "nbsp" => Some(' '),
                "mdash" => Some('—'),
                "ndash" => Some('–'),
                "bull" | "middot" => Some('·'),
                "hellip" => Some('…'),
                "copy" => Some('©'),
                _ if ent.starts_with("#x") || ent.starts_with("#X") => {
                    u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32)
                }
                _ if ent.starts_with('#') => ent[1..].parse::<u32>().ok().and_then(char::from_u32),
                _ => None,
            };
            if let Some(ch) = decoded {
                out.push(ch);
                rest = &after[semi + 1..];
                continue;
            }
        }
        out.push('&');
        rest = after;
    }
    out.push_str(rest);
    out
}

impl App {
    /// Open the address/search keyboard sheet pre-filled with the current URL.
    pub(super) fn open_browser_address(&mut self) {
        self.state.browser.input = self.state.browser.current_url().unwrap_or("").to_string();
        self.state.layer = Layer::Letters;
        self.open(Screen::BrowserAddress);
    }

    /// Navigate to `raw` (normalizing hosts and search queries), recording it
    /// in browser history when `push_history` is true.
    pub(super) fn browser_navigate(&mut self, raw: &str, push_history: bool) -> Vec<Effect> {
        let Some(url) = normalize_input(raw) else {
            return Vec::new();
        };
        if push_history {
            if let Some(cur) = self.state.browser.cursor {
                self.state.browser.history.truncate(cur + 1);
            } else {
                self.state.browser.history.clear();
            }
            if self.state.browser.history.last() != Some(&url) {
                self.state.browser.history.push(url.clone());
            }
            self.state.browser.cursor = Some(self.state.browser.history.len() - 1);
        }
        self.reset_browser_scroll();
        if !self.state.online() {
            let why = self
                .state
                .lang
                .among(
                    "未连接无线网络，请先前往无线网络设置连接 Wi-Fi 后重试。",
                    "未連接無線網路，請先前往無線網路設定連接 Wi-Fi 後重試。",
                    "Not connected to WLAN. Join a Wi-Fi network first and try again.",
                )
                .to_string();
            self.state.browser.status = BrowserStatus::Failed { url, why };
            self.refresh();
            return Vec::new();
        }
        self.state.browser.request_id += 1;
        let id = self.state.browser.request_id;
        self.state.browser.status = BrowserStatus::Loading(url.clone());
        self.refresh();
        vec![Effect::FetchPage { id, url }]
    }

    /// Step backward in browser history, or back to the start page before the
    /// earliest entry.
    pub(super) fn browser_back(&mut self) -> Vec<Effect> {
        match (&self.state.browser.status, self.state.browser.cursor) {
            (BrowserStatus::Home, Some(cur)) => {
                let url = self.state.browser.history[cur].clone();
                self.browser_navigate(&url, false)
            }
            (_, Some(cur)) if cur > 0 => {
                self.state.browser.cursor = Some(cur - 1);
                let url = self.state.browser.history[cur - 1].clone();
                self.browser_navigate(&url, false)
            }
            _ => {
                self.state.browser.status = BrowserStatus::Home;
                self.reset_browser_scroll();
                self.refresh();
                Vec::new()
            }
        }
    }

    /// Step forward in browser history.
    pub(super) fn browser_forward(&mut self) -> Vec<Effect> {
        if let Some(cur) = self.state.browser.cursor
            && cur + 1 < self.state.browser.history.len()
        {
            self.state.browser.cursor = Some(cur + 1);
            let url = self.state.browser.history[cur + 1].clone();
            return self.browser_navigate(&url, false);
        }
        Vec::new()
    }

    /// Reload the current URL, if one is open.
    pub(super) fn browser_reload(&mut self) -> Vec<Effect> {
        if let Some(url) = self.state.browser.current_url().map(str::to_string) {
            return self.browser_navigate(&url, false);
        }
        Vec::new()
    }

    fn reset_browser_scroll(&mut self) {
        for (screen, scroll, _) in &mut self.stack {
            if *screen == Screen::Browser {
                *scroll = 0.0;
            }
        }
    }

    /// Receive a fetched web page (or error) from the runtime's HTTP worker.
    pub fn browser_loaded(&mut self, id: u64, outcome: Result<RawWebPage, String>) {
        if self.state.browser.request_id != id {
            return;
        }
        let fallback_url = self.state.browser.current_url().unwrap_or("").to_string();
        self.state.browser.status = match outcome {
            Ok(raw) => {
                let final_url = raw.final_url.clone();
                if let Some(cur) = self.state.browser.cursor
                    && let Some(slot) = self.state.browser.history.get_mut(cur)
                {
                    *slot = final_url;
                }
                BrowserStatus::Loaded(parse_document(raw, self.state.lang))
            }
            Err(why) => BrowserStatus::Failed { url: fallback_url, why },
        };
        if self.screen() == Screen::Browser {
            self.refresh();
        }
        self.dirty = true;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::testing::*;

    #[test]
    fn normalizes_urls_and_search_queries() {
        assert_eq!(normalize_input("  "), None);
        assert_eq!(normalize_input("example.com").as_deref(), Some("https://example.com"));
        assert_eq!(normalize_input("http://192.168.1.1/login").as_deref(), Some("http://192.168.1.1/login"));
        assert_eq!(
            normalize_input("redmi k80 recovery").as_deref(),
            Some("https://cn.bing.com/search?q=redmi+k80+recovery")
        );
    }

    #[test]
    fn resolves_relative_and_root_links_and_parses_html() {
        assert_eq!(
            resolve_href("https://example.com/docs/guide.html", "../about.html").as_deref(),
            Some("https://example.com/docs/../about.html")
        );
        assert_eq!(
            resolve_href("https://example.com/docs/guide.html", "/index.html#top").as_deref(),
            Some("https://example.com/index.html")
        );
        assert_eq!(resolve_href("https://example.com", "javascript:void(0)"), None);

        let html = r#"<!doctype html>
            <html><head><title>Example &amp; Co</title><style>body{color:red}</style></head>
            <body>
                <h1>Welcome</h1>
                <p>Hello <b>Skyward</b> &lt;Recovery&gt;!</p>
                <a href="/more">Read more</a>
            </body></html>"#;
        let page = parse_document(
            RawWebPage {
                final_url: "https://example.com/".into(),
                status: 200,
                content_type: "text/html; charset=utf-8".into(),
                body: html.into(),
            },
            Lang::En,
        );
        assert_eq!(page.title, "Example & Co");
        assert_eq!(
            page.blocks,
            vec![
                DocBlock::Heading("Welcome".into()),
                DocBlock::Paragraph("Hello Skyward <Recovery>!".into()),
                DocBlock::Paragraph("Read more".into()),
            ]
        );
        assert_eq!(page.links, vec![WebLink { label: "Read more".into(), url: "https://example.com/more".into() }]);
    }

    #[test]
    fn desktop_opens_browser_types_url_and_navigates_links_and_history() {
        let (f, i) = (fonts(), info());
        let mut app = App::new(Screen::Desktop, W, H, PPD);
        app.set_wlan(connected("Skyward"));

        assert!(tap(&mut app, &f, &i, Action::Open(Screen::Browser)).is_empty());
        assert_eq!(app.screen(), Screen::Browser);
        assert!(crate::pages::tile_of(&app.theme(), Screen::Browser).is_some());

        // Tap address bar -> type example.com -> Enter fetches https://example.com.
        tap(&mut app, &f, &i, Action::BrowserAddress);
        assert_eq!(app.screen(), Screen::BrowserAddress);
        type_text(&mut app, &f, &i, "example.com");
        let fx = tap(&mut app, &f, &i, Action::Type(Cap::Enter));
        assert_eq!(app.screen(), Screen::Browser);
        assert_eq!(fx, vec![Effect::FetchPage { id: 1, url: "https://example.com".into() }]);

        app.browser_loaded(
            1,
            Ok(RawWebPage {
                final_url: "https://example.com/".into(),
                status: 200,
                content_type: "text/html".into(),
                body: "<html><title>Example</title><body><h1>Example Domain</h1><a href=\"/next\">Next</a></body></html>".into(),
            }),
        );
        let fx = tap(&mut app, &f, &i, Action::BrowserOpenLink(0));
        assert_eq!(fx, vec![Effect::FetchPage { id: 2, url: "https://example.com/next".into() }]);

        // Back returns to the first URL in history.
        let fx = tap(&mut app, &f, &i, Action::BrowserBack);
        assert_eq!(fx, vec![Effect::FetchPage { id: 3, url: "https://example.com/".into() }]);
    }
}
