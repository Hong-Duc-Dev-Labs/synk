//! Spotlight của S.ynk — lõi tìm kiếm nhanh (không giao diện):
//! - `parse_query`: tiền tố `=` (máy tính), `?` (tìm web), còn lại tự nhận.
//! - `search`: điều phối provider theo thứ tự: máy tính → hành động S.ynk → ứng dụng Start Menu
//!   → đường dẫn/tệp → URL → tìm web dự phòng.
//! - `matcher`: so khớp mờ + xếp hạng; `calc`: máy tính nội tuyến.
//! - `apps`: quét lối tắt Start Menu (một lần, cache) + vài app hệ thống; `shell_open`: mở bằng Windows.

pub mod calc;
pub mod matcher;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::LazyLock;

const MAX_ACTIONS: usize = 8;
const MAX_APPS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Calc,
    Action,
    App,
    Url,
    Path,
    Web,
}

impl HitKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Calc => "Tính toán",
            Self::Action => "Hành động",
            Self::App => "Ứng dụng",
            Self::Url => "Liên kết",
            Self::Path => "Đường dẫn",
            Self::Web => "Tìm trên web",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub kind: HitKind,
    pub title: String,
    pub subtitle: String,
    /// khoá icon cho giao diện (rỗng = giao diện tự vẽ chữ/viết tắt)
    pub icon: String,
    /// giá trị thực thi: đường dẫn app / id hành động / URL / kết quả máy tính
    pub payload: String,
    pub score: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AppEntry {
    pub name: String,
    pub path: String,
    /// nơi xuất hiện (tên thư mục Start Menu hoặc "Windows")
    pub hint: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionDef {
    pub id: &'static str,
    pub title: &'static str,
    pub subtitle: &'static str,
    pub keywords: &'static [&'static str],
    pub icon: &'static str,
}

/// Hành động có sẵn của S.ynk (id được `crates/synk/src/spotlight.rs` thực thi).
pub const ACTIONS: &[ActionDef] = &[
    ActionDef { id: "cap-region", title: "Chụp vùng / cửa sổ", subtitle: "Chụp màn hình rồi vẽ chú thích, OCR", keywords: &["chup", "vung", "cua so", "screenshot", "capture", "region"], icon: "image" },
    ActionDef { id: "cap-full", title: "Chụp toàn màn hình", subtitle: "Chụp màn đang có con trỏ, lưu & chép ngay", keywords: &["chup", "toan man", "full", "screenshot"], icon: "image" },
    ActionDef { id: "rec", title: "Quay / dừng quay màn hình", subtitle: "Ghi video màn hình đang có con trỏ", keywords: &["quay", "video", "record", "screen"], icon: "pulse" },
    ActionDef { id: "pick", title: "Hút màu màn hình", subtitle: "Chọn điểm, chép mã HEX", keywords: &["hut mau", "color", "pick", "hex"], icon: "palette" },
    ActionDef { id: "home", title: "Mở Trang chủ S.ynk", subtitle: "Ổ USB, sức khoẻ ổ, chỉ số", keywords: &["trang chu", "home", "synk", "mo"], icon: "sparkle" },
    ActionDef { id: "eject", title: "Tháo ổ an toàn", subtitle: "Màn tháo ổ & app đang giữ ổ", keywords: &["thao o", "eject", "usb", "an toan"], icon: "layers" },
    ActionDef { id: "clean", title: "Dọn dẹp ổ C", subtitle: "Rác, bộ nhớ đệm, tự khởi động", keywords: &["don dep", "clean", "rac", "boost"], icon: "trash" },
    ActionDef { id: "keys", title: "Hiện phím / chuột", subtitle: "Lớp phủ hiện phím tắt khi quay", keywords: &["hien phim", "keys", "keyboard", "mouse"], icon: "keyboard" },
    ActionDef { id: "fonts", title: "Quản lý font", subtitle: "Font đã cài, cài / gỡ font", keywords: &["font", "quan ly font", "fonts"], icon: "font" },
    ActionDef { id: "premiere", title: "Chuyển project Premiere", subtitle: "Pr 2022 ⇄ Pr 2026 (.prproj)", keywords: &["premiere", "prproj", "chuyen", "project"], icon: "repeat" },
    ActionDef { id: "devices", title: "Thiết bị", subtitle: "Chuột, bàn phím, DAC, tai nghe, Bluetooth", keywords: &["thiet bi", "devices", "mouse", "dac", "bluetooth"], icon: "mouse" },
    ActionDef { id: "settings", title: "Cài đặt S.ynk", subtitle: "Chung, lưu trữ, cập nhật, phím tắt", keywords: &["cai dat", "settings", "preferences"], icon: "gear" },
    ActionDef { id: "save-folder", title: "Mở thư mục ảnh S.ynk", subtitle: "Ảnh / video đã chụp & quay", keywords: &["thu muc", "folder", "anh", "capture"], icon: "folder" },
    ActionDef { id: "backup", title: "Sao lưu nhanh ổ USB", subtitle: "Chép thư mục nguồn đã chọn", keywords: &["sao luu", "backup"], icon: "cloud" },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Auto,
    Calc,
    Web,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Parsed {
    pub mode: Mode,
    pub body: String,
}

/// Tiền tố `=` → máy tính (ép tính), `?` → tìm web; còn lại tự nhận.
pub fn parse_query(raw: &str) -> Parsed {
    let s = raw.trim();
    if let Some(rest) = s.strip_prefix('=') {
        return Parsed { mode: Mode::Calc, body: rest.trim().to_string() };
    }
    if let Some(rest) = s.strip_prefix('?') {
        return Parsed { mode: Mode::Web, body: rest.trim().to_string() };
    }
    Parsed { mode: Mode::Auto, body: s.to_string() }
}

/// Nhận diện URL / tên miền gõ nhanh ("github.com", "https://…").
pub fn url_like(s: &str) -> Option<String> {
    let q = s.trim();
    if q.is_empty() || q.chars().any(|c| c.is_whitespace()) {
        return None;
    }
    let lower = q.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        return Some(q.to_string());
    }
    let host = q.split('/').next().unwrap_or("");
    let host = host.split(':').next().unwrap_or(host);
    let host = host.split('?').next().unwrap_or(host);
    if host.is_empty() || host.contains('@') {
        return None;
    }
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() < 2 || parts.iter().any(|p| p.is_empty()) {
        return None;
    }
    if !parts.iter().all(|p| p.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')) {
        return None;
    }
    let tld = parts[parts.len() - 1].to_ascii_lowercase();
    if tld.len() < 2 || !tld.chars().all(|c| c.is_ascii_alphabetic()) {
        return None;
    }
    // tránh coi tên tệp là tên miền
    const FILES: [&str; 12] = ["exe", "lnk", "txt", "md", "png", "jpg", "jpeg", "pdf", "docx", "prproj", "mp4", "zip"];
    if FILES.contains(&tld.as_str()) {
        return None;
    }
    Some(format!("https://{q}"))
}

/// Mã hoá query cho Google (UTF-8 percent-encoding, không cần crate ngoài).
pub fn web_search_url(q: &str) -> String {
    let mut out = String::from("https://www.google.com/search?q=");
    for b in q.trim().as_bytes() {
        match *b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => out.push(*b as char),
            b' ' => out.push_str("%20"),
            x => out.push_str(&format!("%{x:02X}")),
        }
    }
    out
}

fn calc_hit(h: calc::EvalHit) -> Hit {
    Hit {
        kind: HitKind::Calc,
        title: h.text.clone(),
        subtitle: format!("{} · Enter để chép kết quả", h.expr),
        icon: String::new(),
        payload: h.text,
        score: 10_000,
    }
}

fn action_hit(a: &ActionDef, score: i32) -> Hit {
    Hit { kind: HitKind::Action, title: a.title.to_string(), subtitle: a.subtitle.to_string(), icon: a.icon.to_string(), payload: a.id.to_string(), score }
}

fn app_hit(a: &AppEntry, score: i32) -> Hit {
    let sub = if a.hint.is_empty() { "Ứng dụng".to_string() } else { format!("Ứng dụng · {}", a.hint) };
    Hit { kind: HitKind::App, title: a.name.clone(), subtitle: sub, icon: String::new(), payload: a.path.clone(), score }
}

fn web_hit(q: &str) -> Hit {
    let q = q.trim();
    Hit {
        kind: HitKind::Web,
        title: format!("Tìm trên web: {q}"),
        subtitle: "Google · Enter để mở trình duyệt".into(),
        icon: "cb-search".into(),
        payload: web_search_url(q),
        score: 0,
    }
}

fn url_hit(url: String) -> Hit {
    Hit { kind: HitKind::Url, title: format!("Mở {url}"), subtitle: "Liên kết · Enter để mở trình duyệt".into(), icon: "cloud".into(), payload: url, score: 100 }
}

/// Tìm kiếm thuần (không đụng đĩa) — dùng cho giao diện và unit test.
pub fn search(query: &str, apps: &[AppEntry]) -> Vec<Hit> {
    search_with(query, apps, None)
}

/// Như [`search`] nhưng thêm kết quả mở tệp/thư mục đã kiểm tra tồn tại (xem [`path_hit`]).
pub fn search_with(query: &str, apps: &[AppEntry], path: Option<Hit>) -> Vec<Hit> {
    let parsed = parse_query(query);
    match parsed.mode {
        Mode::Web => {
            if parsed.body.is_empty() {
                return Vec::new();
            }
            return vec![web_hit(&parsed.body)];
        }
        Mode::Calc => {
            if let Some(h) = calc::query(&format!("={}", parsed.body)) {
                return vec![calc_hit(h)];
            }
            return if parsed.body.is_empty() { Vec::new() } else { vec![web_hit(&parsed.body)] };
        }
        Mode::Auto => {}
    }
    let q = parsed.body.as_str();
    if q.is_empty() {
        return ACTIONS.iter().take(MAX_ACTIONS).map(|a| action_hit(a, 0)).collect();
    }

    let mut out: Vec<Hit> = Vec::new();

    // 1. máy tính nội tuyến
    if let Some(c) = calc::query(q) {
        out.push(calc_hit(c));
    }

    // 2. hành động S.ynk
    let mut acts: Vec<(i32, &ActionDef)> = ACTIONS
        .iter()
        .filter_map(|a| {
            let mut extras: Vec<&str> = Vec::with_capacity(a.keywords.len() + 1);
            extras.push(a.subtitle);
            extras.extend_from_slice(a.keywords);
            matcher::score_fields(q, a.title, &extras).map(|s| (s, a))
        })
        .collect();
    // sắp ổn định: điểm bằng nhau giữ thứ tự trong ACTIONS
    acts.sort_by(|a, b| b.0.cmp(&a.0));
    let acts: Vec<Hit> = acts.into_iter().take(MAX_ACTIONS).map(|(s, a)| action_hit(a, s)).collect();

    // 3. ứng dụng Start Menu
    let mut apps_hit: Vec<(i32, &AppEntry)> = apps
        .iter()
        .filter_map(|a| {
            let hints = [a.hint.as_str()];
            matcher::score_fields(q, &a.name, &hints).map(|s| (s, a))
        })
        .collect();
    apps_hit.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.len().cmp(&b.1.name.len())).then_with(|| a.1.name.cmp(&b.1.name)));
    let apps: Vec<Hit> = apps_hit.into_iter().take(MAX_APPS).map(|(s, a)| app_hit(a, s)).collect();

    // Ứng dụng khớp tốt hơn hành động (vd gõ tên app) → nhóm ứng dụng đứng trước; vẫn giữ nhãn nhóm rõ ràng.
    let apps_first = match (acts.first(), apps.first()) {
        (Some(a), Some(b)) => b.score > a.score,
        (None, Some(_)) => true,
        _ => false,
    };
    if apps_first {
        out.extend(apps);
        out.extend(acts);
    } else {
        out.extend(acts);
        out.extend(apps);
    }

    // 4. đường dẫn có thật (nếu có) hoặc URL gõ nhanh
    if let Some(p) = path {
        out.push(p);
    } else if let Some(u) = url_like(q) {
        out.push(url_hit(u));
        return out;
    }

    // 5. tìm web dự phòng — luôn có cho câu gõ tự do
    if !out.iter().any(|h| h.kind == HitKind::Path) {
        out.push(web_hit(q));
    }
    out
}

/// Nếu `query` là đường dẫn có thật trên máy → gợi ý mở tệp / thư mục.
pub fn path_hit(query: &str) -> Option<Hit> {
    let q = query.trim().trim_matches('"');
    if q.is_empty() {
        return None;
    }
    let expanded = if let Some(rest) = q.strip_prefix("~/").or_else(|| q.strip_prefix("~\\")) {
        std::env::var_os("USERPROFILE").map(PathBuf::from)?.join(rest)
    } else {
        let p = PathBuf::from(q);
        let looks = p.is_absolute() || q.starts_with('.') || q.contains('\\') || q.contains('/');
        if !looks {
            return None;
        }
        p
    };
    if !expanded.exists() {
        return None;
    }
    let display = expanded.display().to_string();
    let title = expanded.file_name().map(|n| n.to_string_lossy().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| display.clone());
    let sub = if expanded.is_dir() { "Mở thư mục" } else { "Mở tệp" };
    Some(Hit {
        kind: HitKind::Path,
        title,
        subtitle: format!("{sub} · {display}"),
        icon: "folder".into(),
        payload: display,
        score: 90,
    })
}

/// Mở đường dẫn / tệp / lối tắt / URL bằng trình xử lý mặc định của Windows.
pub fn shell_open(target: &str) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let wide = |s: &str| s.encode_utf16().chain(Some(0)).collect::<Vec<u16>>();
    let (op, f) = (wide("open"), wide(target));
    let r = unsafe { ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(f.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if (r.0 as isize) <= 32 {
        return Err(format!("Windows không mở được: {target}"));
    }
    Ok(())
}

// ---------------------------------------------------------------- danh sách ứng dụng (quét 1 lần)

static APPS: LazyLock<Vec<AppEntry>> = LazyLock::new(scan_apps);

/// Danh sách ứng dụng đã cache (Start Menu + app hệ thống). Lần đầu quét vài chục ms.
pub fn apps() -> &'static [AppEntry] {
    &APPS
}

/// Quét sẵn ở luồng nền lúc khởi động để lần mở Spotlight đầu tiên không chờ.
pub fn warm_apps() {
    std::thread::spawn(|| {
        let _ = apps();
    });
}

fn scan_apps() -> Vec<AppEntry> {
    let mut out: Vec<AppEntry> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut roots: Vec<PathBuf> = Vec::new();
    if let Some(appdata) = std::env::var_os("APPDATA") {
        roots.push(PathBuf::from(appdata).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    if let Some(pd) = std::env::var_os("PROGRAMDATA") {
        roots.push(PathBuf::from(pd).join(r"Microsoft\Windows\Start Menu\Programs"));
    }
    for root in roots {
        walk_dir(&root, &root, 0, &mut seen, &mut out);
    }
    // app hệ thống hay dùng (Windows 11 để UWP khỏi thư mục Start Menu Programs)
    if let Some(win) = std::env::var_os("WINDIR").or_else(|| std::env::var_os("SystemRoot")) {
        let win = PathBuf::from(win);
        let sys = win.join("System32");
        const SYS: [(&str, &str, bool); 8] = [
            ("Notepad", "notepad.exe", false),
            ("Paint", "mspaint.exe", false),
            ("Calculator", "calc.exe", false),
            ("File Explorer", "explorer.exe", true),
            ("Command Prompt", "cmd.exe", false),
            ("Task Manager", "taskmgr.exe", false),
            ("Windows Terminal", "wt.exe", false),
            ("PowerShell", "powershell.exe", false),
        ];
        for (name, exe, in_root) in SYS {
            let p = if in_root { win.join(exe) } else { sys.join(exe) };
            if p.exists() && seen.insert(name.to_lowercase()) {
                out.push(AppEntry { name: name.to_string(), path: p.display().to_string(), hint: "Windows".into() });
            }
        }
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn walk_dir(root: &Path, dir: &Path, depth: usize, seen: &mut HashSet<String>, out: &mut Vec<AppEntry>) {
    if depth > 4 {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            walk_dir(root, &p, depth + 1, seen, out);
            continue;
        }
        let ext = p.extension().and_then(|x| x.to_str()).map(|s| s.to_ascii_lowercase()).unwrap_or_default();
        if ext != "lnk" && ext != "url" {
            continue;
        }
        let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().trim().to_string()) else { continue };
        if stem.is_empty() || is_junk_shortcut(&stem) {
            continue;
        }
        let key = stem.to_lowercase();
        if !seen.insert(key) {
            continue;
        }
        let hint = p
            .parent()
            .filter(|par| *par != root)
            .and_then(|par| par.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Start Menu".into());
        out.push(AppEntry { name: stem, path: p.display().to_string(), hint });
    }
}

fn is_junk_shortcut(name: &str) -> bool {
    let n = name.to_lowercase();
    ["uninstall", "gỡ cài", "go cai dat", "readme", "license", "website", "help"].iter().any(|k| n.starts_with(k))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn app(name: &str, path: &str, hint: &str) -> AppEntry {
        AppEntry { name: name.into(), path: path.into(), hint: hint.into() }
    }

    fn sample_apps() -> Vec<AppEntry> {
        vec![
            app("Google Chrome", r"C:\Start\Google Chrome.lnk", "Google Chrome"),
            app("Chrome Remote Desktop", r"C:\Start\Chrome Remote Desktop.lnk", "Chrome Remote Desktop"),
            app("Notepad", r"C:\Windows\System32\notepad.exe", "Windows"),
            app("Visual Studio Code", r"C:\Start\Visual Studio Code.lnk", "Visual Studio"),
            app("Spotify", r"C:\Start\Spotify.lnk", "Spotify"),
        ]
    }

    #[test]
    fn query_prefix_parsing() {
        let p = parse_query("  = 2+2 ");
        assert_eq!(p.mode, Mode::Calc);
        assert_eq!(p.body, "2+2");
        let p = parse_query("?rust gpui");
        assert_eq!(p.mode, Mode::Web);
        assert_eq!(p.body, "rust gpui");
        let p = parse_query("chrome");
        assert_eq!(p.mode, Mode::Auto);
        assert_eq!(p.body, "chrome");
    }

    #[test]
    fn url_detection_is_conservative() {
        assert_eq!(url_like("github.com"), Some("https://github.com".into()));
        assert_eq!(url_like("https://example.com/a?b=1"), Some("https://example.com/a?b=1".into()));
        assert_eq!(url_like("docs.rs/serde"), Some("https://docs.rs/serde".into()));
        assert!(url_like("hello world").is_none());
        assert!(url_like("3.14").is_none());
        assert!(url_like("v1.0").is_none());
        assert!(url_like("chrome.exe").is_none());
        assert!(url_like("2+2").is_none());
    }

    #[test]
    fn web_url_encodes_utf8() {
        let u = web_search_url("cách chụp màn hình a&b");
        assert!(u.starts_with("https://www.google.com/search?q="));
        assert!(u.contains("%20"));
        assert!(u.contains("%26"));
        assert!(!u.chars().any(|c| c == ' '));
        assert!(u.contains("%C3%A1"), "ký tự có dấu phải được mã hoá UTF-8");
    }

    #[test]
    fn empty_query_lists_actions_only() {
        let hits = search("", &sample_apps());
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|h| h.kind == HitKind::Action));
        assert_eq!(hits[0].payload, "cap-region");
    }

    #[test]
    fn calculator_result_ranks_first_then_web_fallback() {
        let hits = search("2+2", &sample_apps());
        assert_eq!(hits[0].kind, HitKind::Calc);
        assert_eq!(hits[0].title, "4");
        assert_eq!(hits[0].payload, "4");
        assert_eq!(hits.last().unwrap().kind, HitKind::Web);
    }

    #[test]
    fn forced_calc_and_forced_web() {
        let hits = search("=42", &sample_apps());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, HitKind::Calc);
        assert_eq!(hits[0].title, "42");

        let hits = search("?chrome", &sample_apps());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, HitKind::Web);
        assert!(hits[0].payload.contains("q=chrome"));
    }

    #[test]
    fn action_provider_matches_vietnamese_without_accents() {
        let hits = search("chup", &sample_apps());
        let acts: Vec<&Hit> = hits.iter().filter(|h| h.kind == HitKind::Action).collect();
        assert!(acts.len() >= 2, "phải có cả chụp vùng và chụp toàn màn");
        assert_eq!(acts[0].payload, "cap-region");

        let hits = search("sao luu", &[]);
        assert_eq!(hits[0].kind, HitKind::Action);
        assert_eq!(hits[0].payload, "backup");
    }

    #[test]
    fn app_provider_ranks_title_prefix_and_limits() {
        let hits = search("chrome", &sample_apps());
        let apps: Vec<&Hit> = hits.iter().filter(|h| h.kind == HitKind::App).collect();
        assert_eq!(apps.len(), 2);
        assert_eq!(apps[0].title, "Chrome Remote Desktop", "khớp đầu tên thắng khớp giữa dòng");
        assert_eq!(apps[1].title, "Google Chrome");
        assert_eq!(apps[1].payload, r"C:\Start\Google Chrome.lnk");
    }

    #[test]
    fn strong_app_match_ranks_before_weak_action_subsequence() {
        let hits = search("chrom", &sample_apps());
        assert_eq!(hits[0].kind, HitKind::App, "khớp tên app rõ ràng phải đứng trên hành động chỉ khớp dãy con");
        assert!(!hits.iter().take(2).any(|h| h.kind == HitKind::Action), "nhóm ứng dụng đứng trước nhóm hành động yếu");
    }

    #[test]
    fn app_results_are_limited() {
        let apps: Vec<AppEntry> = (0..20).map(|i| app(&format!("Demo App {i}"), &format!(r"C:\Start\Demo {i}.lnk"), "Demo")).collect();
        let hits = search("demo", &apps);
        assert_eq!(hits.iter().filter(|h| h.kind == HitKind::App).count(), MAX_APPS);
        assert_eq!(hits.last().unwrap().kind, HitKind::Web);
    }

    #[test]
    fn url_provider_short_circuits_web_search() {
        let hits = search("github.com", &sample_apps());
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, HitKind::Url);
        assert_eq!(hits[0].payload, "https://github.com");
    }

    #[test]
    fn path_provider_appears_before_web_and_skips_web() {
        let fake = Hit {
            kind: HitKind::Path,
            title: "notes.txt".into(),
            subtitle: "Mở tệp".into(),
            icon: "folder".into(),
            payload: r"C:\tmp\notes.txt".into(),
            score: 90,
        };
        let hits = search_with("notes", &sample_apps(), Some(fake.clone()));
        let idx = hits.iter().position(|h| h.kind == HitKind::Path).expect("có kết quả đường dẫn");
        assert_eq!(hits[idx], fake);
        assert!(!hits.iter().any(|h| h.kind == HitKind::Web), "đã có đường dẫn thì không cần tìm web");
    }

    #[test]
    fn generic_query_ends_with_web_fallback() {
        let hits = search("rust gpui tutorial", &sample_apps());
        assert_eq!(hits.last().unwrap().kind, HitKind::Web);
        assert!(hits.last().unwrap().payload.starts_with("https://www.google.com/search?q=rust%20gpui"));
    }
}
