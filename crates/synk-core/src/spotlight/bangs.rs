//! Quicklink / web bang + công cụ tìm web:
//! - Tiền tố `g `, `yt `, `gh `, `w `, `ddg `, `bing ` mở thẳng trang tìm kiếm của site đó.
//! - Quicklink người dùng: mỗi dòng `từkhoá = https://…%s` (hoặc `{q}`), dòng sai bị bỏ qua.
//! - Công cụ tìm web mặc định cho `?` và kết quả web dự phòng.

/// Mã hoá UTF-8 percent-encoding cho query (không cần crate ngoài).
pub fn encode_query(q: &str) -> String {
    let mut out = String::with_capacity(q.len() * 3);
    for b in q.trim().as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            b' ' => out.push_str("%20"),
            x => out.push_str(&format!("%{x:02X}")),
        }
    }
    out
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SearchEngine {
    #[default]
    Google,
    Bing,
    DuckDuckGo,
    CocCoc,
}

impl SearchEngine {
    pub const ALL: [SearchEngine; 4] = [Self::Google, Self::Bing, Self::DuckDuckGo, Self::CocCoc];

    pub fn id(self) -> &'static str {
        match self {
            Self::Google => "google",
            Self::Bing => "bing",
            Self::DuckDuckGo => "ddg",
            Self::CocCoc => "coccoc",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Google => "Google",
            Self::Bing => "Bing",
            Self::DuckDuckGo => "DuckDuckGo",
            Self::CocCoc => "Cốc Cốc",
        }
    }

    pub fn from_id(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "google" | "g" => Some(Self::Google),
            "bing" => Some(Self::Bing),
            "ddg" | "duckduckgo" | "duck" => Some(Self::DuckDuckGo),
            "coccoc" | "coc-coc" | "cốc cốc" => Some(Self::CocCoc),
            _ => None,
        }
    }

    pub fn search_url(self, q: &str) -> String {
        let base = match self {
            Self::Google => "https://www.google.com/search?q=",
            Self::Bing => "https://www.bing.com/search?q=",
            Self::DuckDuckGo => "https://duckduckgo.com/?q=",
            Self::CocCoc => "https://coccoc.com/search?query=",
        };
        format!("{base}{}", encode_query(q))
    }
}

pub fn web_search_url_for(engine: SearchEngine, q: &str) -> String {
    engine.search_url(q)
}

pub struct Bang {
    pub key: &'static str,
    pub label: &'static str,
    pub base: &'static str,
}

/// Bang có sẵn: chỉ kích hoạt khi có `từkhoá + khoảng trắng + nội dung`.
pub const BANGS: &[Bang] = &[
    Bang { key: "g", label: "Google", base: "https://www.google.com/search?q=" },
    Bang { key: "yt", label: "YouTube", base: "https://www.youtube.com/results?search_query=" },
    Bang { key: "gh", label: "GitHub", base: "https://github.com/search?q=" },
    Bang { key: "w", label: "Wikipedia tiếng Việt", base: "https://vi.wikipedia.org/w/index.php?search=" },
    Bang { key: "ddg", label: "DuckDuckGo", base: "https://duckduckgo.com/?q=" },
    Bang { key: "bing", label: "Bing", base: "https://www.bing.com/search?q=" },
];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Quicklink {
    /// từ khoá viết thường
    pub keyword: String,
    /// mẫu URL có `%s` hoặc `{q}`
    pub template: String,
}

fn valid_keyword(k: &str) -> bool {
    !k.is_empty() && k.chars().count() <= 32 && k.chars().all(|c| c.is_alphanumeric() || matches!(c, '_' | '-' | '.'))
}

fn valid_template(t: &str) -> bool {
    let low = t.to_ascii_lowercase();
    if !(low.starts_with("http://") || low.starts_with("https://")) {
        return false;
    }
    if t.chars().any(char::is_whitespace) {
        return false;
    }
    t.contains("%s") || t.contains("{q}")
}

/// Parse chịu lỗi các dòng `từkhoá = URL`: bỏ dòng trống / chú thích `#` / dòng sai.
/// Trùng từ khoá: giữ dòng đầu tiên.
pub fn parse_quicklinks(raw: &str) -> Vec<Quicklink> {
    let mut out: Vec<Quicklink> = Vec::new();
    for line in raw.lines() {
        let line = line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((k, t)) = line.split_once('=') else { continue };
        let keyword = k.trim().to_lowercase();
        let template = t.trim();
        if !valid_keyword(&keyword) || !valid_template(template) {
            continue;
        }
        if out.iter().any(|q| q.keyword == keyword) {
            continue;
        }
        out.push(Quicklink { keyword, template: template.to_string() });
    }
    out
}

/// Thay `%s` / `{q}` bằng query đã percent-encode.
pub fn expand_quicklink(template: &str, arg: &str) -> String {
    let enc = encode_query(arg);
    template.replace("%s", &enc).replace("{q}", &enc)
}

/// Tên miền gọn từ URL để đặt nhãn cho quicklink tự định nghĩa.
pub fn url_host(url: &str) -> String {
    let rest = url.split_once("://").map(|(_, r)| r).unwrap_or(url);
    let host = rest.split(['/', '?', '#']).next().unwrap_or("").trim();
    let host = host.strip_prefix("www.").unwrap_or(host);
    if host.is_empty() {
        "web".into()
    } else {
        host.to_string()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BangMatch {
    pub url: String,
    /// tên site / miền để hiện trên tiêu đề + phụ đề
    pub label: String,
    /// phần query người dùng nhập sau từ khoá
    pub query: String,
}

/// Nhận dạng `<từkhoá> <nội dung>` ở đầu truy vấn (không kích hoạt khi chỉ có từ khoá,
/// hoặc chữ dính liền như `google`). Quicklink người dùng được ưu tiên hơn bang có sẵn.
pub fn parse_bang(raw: &str, quicklinks_raw: &str) -> Option<BangMatch> {
    let q = raw.trim();
    let ws = q.find(char::is_whitespace)?;
    let key = &q[..ws];
    let arg = q[ws..].trim();
    if arg.is_empty() {
        return None;
    }
    let key_low = key.to_lowercase();
    for ql in parse_quicklinks(quicklinks_raw) {
        if ql.keyword == key_low {
            return Some(BangMatch { url: expand_quicklink(&ql.template, arg), label: url_host(&ql.template), query: arg.to_string() });
        }
    }
    for b in BANGS {
        if b.key.eq_ignore_ascii_case(key) {
            return Some(BangMatch { url: format!("{}{}", b.base, encode_query(arg)), label: b.label.to_string(), query: arg.to_string() });
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn engines_encode_utf8_and_differ() {
        let q = "cách chụp màn hình a&b";
        let g = SearchEngine::Google.search_url(q);
        let b = SearchEngine::Bing.search_url(q);
        let d = SearchEngine::DuckDuckGo.search_url(q);
        let c = SearchEngine::CocCoc.search_url(q);
        assert!(g.starts_with("https://www.google.com/search?q="));
        assert!(b.starts_with("https://www.bing.com/search?q="));
        assert!(d.starts_with("https://duckduckgo.com/?q="));
        assert!(c.starts_with("https://coccoc.com/search?query="));
        for u in [&g, &b, &d, &c] {
            assert!(u.contains("c%C3%A1ch%20ch%E1%BB%A5p"), "{u}");
            assert!(u.contains("%26"), "{u}");
            assert!(!u.chars().any(|ch| ch == ' '), "{u}");
        }
        assert_eq!(SearchEngine::from_id("bing"), Some(SearchEngine::Bing));
        assert_eq!(SearchEngine::from_id("DDG"), Some(SearchEngine::DuckDuckGo));
        assert_eq!(SearchEngine::from_id("coccoc"), Some(SearchEngine::CocCoc));
        assert_eq!(SearchEngine::from_id("google"), Some(SearchEngine::Google));
        assert_eq!(SearchEngine::from_id("khac"), None);
    }

    #[test]
    fn quicklinks_lenient_parse_and_expand() {
        let raw = "\u{feff}# chú thích\n\nfb = https://www.facebook.com/search/top?q=%s\ntrống =\n= https://x.com?q=%s\nbad = not-a-url %s\nsai2 = https://example.com/a b?q=%s\nfb = https://dup.example/?q=%s\nyt2 = https://www.youtube.com/results?search_query={q}\n";
        let qs = parse_quicklinks(raw);
        assert_eq!(qs.len(), 2, "{qs:?}");
        assert_eq!(qs[0].keyword, "fb");
        assert_eq!(qs[0].template, "https://www.facebook.com/search/top?q=%s");
        assert_eq!(qs[1].keyword, "yt2");
        assert_eq!(expand_quicklink(&qs[0].template, "s.ynk & rust"), "https://www.facebook.com/search/top?q=s.ynk%20%26%20rust");
        assert_eq!(expand_quicklink(&qs[1].template, "a b"), "https://www.youtube.com/results?search_query=a%20b");
        assert_eq!(url_host("https://www.facebook.com/search/top?q=x"), "facebook.com");
    }

    #[test]
    fn bangs_strict_rules() {
        let m = parse_bang("g rust lang", "").unwrap();
        assert_eq!(m.label, "Google");
        assert_eq!(m.url, "https://www.google.com/search?q=rust%20lang");
        assert_eq!(m.query, "rust lang");
        assert_eq!(parse_bang("yt nhạc", "").unwrap().url, "https://www.youtube.com/results?search_query=nh%E1%BA%A1c");
        assert_eq!(parse_bang("gh gpui", "").unwrap().url, "https://github.com/search?q=gpui");
        assert!(parse_bang("w tiếng việt", "").unwrap().url.starts_with("https://vi.wikipedia.org/w/index.php?search="));
        assert_eq!(parse_bang("ddg a b", "").unwrap().url, "https://duckduckgo.com/?q=a%20b");
        assert_eq!(parse_bang("bing a b", "").unwrap().url, "https://www.bing.com/search?q=a%20b");

        // không kích hoạt khi thiếu đối số hoặc dính liền
        assert!(parse_bang("g", "").is_none());
        assert!(parse_bang("g   ", "").is_none());
        assert!(parse_bang("google", "").is_none());
        assert!(parse_bang("google chrome", "").is_none());
        assert!(parse_bang("gh", "").is_none());
        assert!(parse_bang("xyz abc", "").is_none());
        // quicklink người dùng
        let m = parse_bang("fb chợ tốt", "fb = https://www.facebook.com/search/top?q=%s\n").unwrap();
        assert_eq!(m.label, "facebook.com");
        assert_eq!(m.url, "https://www.facebook.com/search/top?q=ch%E1%BB%A3%20t%E1%BB%91t");
        // quicklink override bang có sẵn
        let m = parse_bang("g foo", "g = https://example.com/?q=%s\n").unwrap();
        assert_eq!(m.url, "https://example.com/?q=foo");
    }
}
