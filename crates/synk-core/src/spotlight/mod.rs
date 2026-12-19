//! Spotlight của S.ynk — lõi tìm kiếm nhanh (không giao diện):
//! - `parse_query`: tiền tố `=` (máy tính), `?` (tìm web), còn lại tự nhận.
//! - `search`: điều phối provider theo thứ tự: máy tính → hành động S.ynk → ứng dụng Start Menu
//!   → đường dẫn/tệp → URL → tìm web dự phòng.
//! - `matcher`: so khớp mờ + xếp hạng; `calc`: máy tính nội tuyến.
//! - `apps`: quét lối tắt Start Menu (một lần, cache) + vài app hệ thống; `shell_open`: mở bằng Windows.

pub mod calc;
pub mod matcher;
pub mod widgets;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, LazyLock, Mutex};

use crate::settings;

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

#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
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
            // nhãn nguồn ("App Paths", "Windows", "Microsoft Store") chỉ để hiển thị, không đưa vào so khớp
            let hints: Vec<&str> = if matches!(a.hint.as_str(), "App Paths" | "Windows" | "Microsoft Store" | "Start Menu") {
                Vec::new()
            } else {
                vec![a.hint.as_str()]
            };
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

fn is_shell_target(target: &str) -> bool {
    target.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("shell:"))
}

/// Mở đường dẫn / tệp / lối tắt / URL bằng trình xử lý mặc định của Windows.
pub fn shell_open(target: &str) -> Result<(), String> {
    if is_shell_target(target) {
        use std::process::Command;
        return Command::new("explorer.exe").arg(target).spawn().map(|_| ()).map_err(|e| format!("Windows không mở được: {target} ({e})"));
    }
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

/// Cache danh sách app: nạp nhanh Start Menu + app hệ thống + App Paths (~vài chục ms) để Spotlight mở ngay;
/// `shell:AppsFolder` (COM, có thể chậm vài giây trên máy nhiều app) quét tiếp ở luồng nền rồi gộp vào cache.
fn apps_cache_path() -> PathBuf {
    settings::settings_file().with_file_name("spot-apps-cache.json")
}

/// Cache AppsFolder có thời hạn: COM lỗi thì cache cũ vẫn hết hạn thay vì sống mãi.
const APPS_CACHE_TTL: u64 = 24 * 60 * 60;

#[derive(serde::Serialize, serde::Deserialize)]
struct AppsCache {
    saved_at: u64,
    apps: Vec<AppEntry>,
}

fn now_secs() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn load_cached_apps() -> Vec<AppEntry> {
    let raw = std::fs::read_to_string(apps_cache_path()).ok();
    parse_cached_apps(raw.as_deref(), now_secs()).unwrap_or_default()
}

fn parse_cached_apps(raw: Option<&str>, now: u64) -> Option<Vec<AppEntry>> {
    let c: AppsCache = serde_json::from_str(raw?).ok()?;
    (now.saturating_sub(c.saved_at) <= APPS_CACHE_TTL).then_some(c.apps)
}

fn save_cached_apps(slow: &[AppEntry]) {
    let cache = AppsCache { saved_at: now_secs(), apps: slow.to_vec() };
    if let Ok(s) = serde_json::to_string(&cache) {
        let p = apps_cache_path();
        let tmp = p.with_extension("json.tmp");
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, &p);
        }
    }
}

static APPS: LazyLock<Mutex<Arc<Vec<AppEntry>>>> = LazyLock::new(|| {
    // nạp nhanh: Start Menu + app hệ thống + cache AppsFolder lần trước, App Paths bổ sung sau cùng
    let fast = Arc::new(scan_apps_fast(true));
    std::thread::spawn(|| {
        let slow = scan_apps_folder_only();
        if slow.is_empty() {
            return;
        }
        save_cached_apps(&slow);
        // dựng lại danh sách sạch từ nguồn tươi rồi gộp: Start Menu → AppsFolder → App Paths
        let base = scan_start_system();
        let paths = scan_app_paths_only();
        let merged = merge_app_sources(base, slow, paths);
        *APPS.lock().unwrap() = Arc::new(merged);
    });
    Mutex::new(fast)
});

/// Danh sách ứng dụng đã cache (Start Menu + app hệ thống + AppsFolder + App Paths).
/// Trả `Arc` rẻ để giữ ảnh chụp ổn định trong lúc Spotlight mở.
pub fn apps() -> Arc<Vec<AppEntry>> {
    APPS.lock().unwrap().clone()
}

/// Quét sẵn ở luồng nền lúc khởi động để lần mở Spotlight đầu tiên không chờ.
pub fn warm_apps() {
    std::thread::spawn(|| {
        let _ = apps();
    });
}

/// Thứ tự nguồn thật: Start Menu + app hệ thống, rồi AppsFolder (AUMID), cuối cùng App Paths bổ sung.
fn merge_app_sources(base: Vec<AppEntry>, folder: Vec<AppEntry>, paths: Vec<AppEntry>) -> Vec<AppEntry> {
    let mut out: Vec<AppEntry> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for e in base.into_iter().chain(folder) {
        push_app(&mut out, &mut seen, e);
    }
    for e in paths {
        // App Paths chỉ bổ sung: nếu tên exe gốc đã có từ Start Menu / AppsFolder thì bỏ (vd PowerShell.exe)
        if e.hint == "App Paths" {
            if let Some(stem) = Path::new(&e.path).file_stem().and_then(|s| s.to_str()) {
                if seen.contains(&stem.trim().to_lowercase()) {
                    continue;
                }
            }
        }
        push_app(&mut out, &mut seen, e);
    }
    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    out
}

fn scan_apps_fast(with_cache: bool) -> Vec<AppEntry> {
    let base = scan_start_system();
    let folder = if with_cache { load_cached_apps() } else { Vec::new() };
    let paths = scan_app_paths_only();
    merge_app_sources(base, folder, paths)
}

fn scan_start_system() -> Vec<AppEntry> {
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
            if p.exists() {
                push_app(&mut out, &mut seen, AppEntry { name: name.to_string(), path: p.display().to_string(), hint: "Windows".into() });
            }
        }
    }
    out
}

fn scan_app_paths_only() -> Vec<AppEntry> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    scan_app_paths(&mut out, &mut seen);
    out
}

/// Chỉ quét shell:AppsFolder (MSIX / Store + app đăng ký AUMID) — chạy nền, gộp sau.
fn scan_apps_folder_only() -> Vec<AppEntry> {
    let mut out: Vec<AppEntry> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    scan_apps_folder(&mut out, &mut seen);
    out
}

/// Thêm app nếu tên chưa có (khử trùng theo tên không phân biệt hoa thường) và không phải mục rác.
fn push_app(out: &mut Vec<AppEntry>, seen: &mut HashSet<String>, e: AppEntry) -> bool {
    let key = e.name.trim().to_lowercase();
    if key.is_empty() || is_junk_shortcut(&key) || !seen.insert(key) {
        return false;
    }
    out.push(e);
    true
}

/// Một mục trong shell:AppsFolder → AppEntry (mở bằng `explorer shell:AppsFolder\<AUMID>`).
fn apps_folder_app(name: &str, parsing: &str) -> Option<AppEntry> {
    let name = name.trim();
    let parsing = parsing.trim();
    if name.is_empty() || parsing.is_empty() || is_junk_shortcut(name) {
        return None;
    }
    let hint = if parsing.contains('!') { "Microsoft Store" } else { "Windows" };
    Some(AppEntry { name: name.to_string(), path: format!(r"shell:AppsFolder\{parsing}"), hint: hint.into() })
}

/// Tên hiển thị từ tên khoá App Paths (`claude.exe` → `claude`), bỏ mục rác.
fn app_path_name(key: &str) -> Option<String> {
    let k = key.trim();
    let stem = if k.len() >= 4 && k.as_bytes()[k.len() - 4..].eq_ignore_ascii_case(b".exe") { &k[..k.len() - 4] } else { k };
    let stem = stem.trim();
    if stem.is_empty() || is_junk_shortcut(stem) {
        return None;
    }
    Some(stem.to_string())
}

fn is_windowsapps_path(path: &str) -> bool {
    path.to_ascii_lowercase().contains(r"\windowsapps\")
}

/// Khoá App Paths kiểu helper/updater/server/askpass/proxy… không phải app người dùng muốn mở.
fn is_junk_app_path(key_or_name: &str) -> bool {
    let s = key_or_name.to_ascii_lowercase();
    ["update", "updater", "helper", "server", "askpass", "proxy", "setup", "install", "tabtip", "winget", "crash", "make-data", "elevation"]
        .iter()
        .any(|k| s.contains(k))
}

fn is_doc_shortcut(stem: &str) -> bool {
    let s = stem.to_ascii_lowercase();
    [".chm", ".url", ".pdf", ".htm", ".html", ".txt", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx"].iter().any(|e| s.ends_with(e))
}

/// Liệt kê shell:AppsFolder qua COM (IShellItem › IEnumShellItems), không spawn PowerShell.
fn scan_apps_folder(out: &mut Vec<AppEntry>, seen: &mut HashSet<String>) {
    use windows::core::PWSTR;
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::UI::Shell::{BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING};
    unsafe {
        let co = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let inited = co.is_ok();
        let res = (|| -> windows::core::Result<()> {
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, Default::default(), None)?;
            let en: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let name_of = |it: &IShellItem, sig| -> Option<String> {
                let p: PWSTR = it.GetDisplayName(sig).ok()?;
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as _));
                s
            };
            for _ in 0..1000 {
                let mut items: [Option<IShellItem>; 1] = [None];
                let mut got = 0u32;
                if en.Next(&mut items, Some(&mut got)).is_err() || got == 0 {
                    break;
                }
                let Some(it) = items[0].take() else { continue };
                let name = name_of(&it, SIGDN_NORMALDISPLAY).unwrap_or_default();
                let parsing = name_of(&it, SIGDN_PARENTRELATIVEPARSING).unwrap_or_default();
                if let Some(e) = apps_folder_app(&name, &parsing) {
                    push_app(out, seen, e);
                }
            }
            Ok(())
        })();
        let _ = res;
        if inited {
            CoUninitialize();
        }
    }
}

/// App Paths trong registry (HKLM + HKCU): app cài đặt không tạo lối tắt Start Menu.
fn scan_app_paths(out: &mut Vec<AppEntry>, seen: &mut HashSet<String>) {
    use windows::core::{PCWSTR, PWSTR};
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegGetValueW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_64KEY, REG_EXPAND_SZ, RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ};
    const BASE: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\App Paths";
    let wbase = crate::util::wide(BASE);
    for root in [HKEY_LOCAL_MACHINE, HKEY_CURRENT_USER] {
        let mut key = HKEY::default();
        if unsafe { RegOpenKeyExW(root, PCWSTR(wbase.as_ptr()), Some(0), KEY_READ | KEY_WOW64_64KEY, &mut key) } != ERROR_SUCCESS {
            continue;
        }
        for i in 0..512u32 {
            let mut buf = [0u16; 512];
            let mut len = buf.len() as u32;
            let r = unsafe { RegEnumKeyExW(key, i, Some(PWSTR(buf.as_mut_ptr())), &mut len, None, None, None, None) };
            if r != ERROR_SUCCESS {
                break;
            }
            let sub = String::from_utf16_lossy(&buf[..len as usize]);
            let Some(name) = app_path_name(&sub) else { continue };
            let full = crate::util::wide(&format!(r"{BASE}\{sub}"));
            let mut ty = windows::Win32::System::Registry::REG_VALUE_TYPE(0);
            let mut n = 0u32;
            let flags = RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ;
            if unsafe { RegGetValueW(root, PCWSTR(full.as_ptr()), PCWSTR::null(), flags, Some(&mut ty), None, Some(&mut n)) } != ERROR_SUCCESS || n < 2 {
                continue;
            }
            let mut data = vec![0u8; n as usize];
            if unsafe { RegGetValueW(root, PCWSTR(full.as_ptr()), PCWSTR::null(), flags, Some(&mut ty), Some(data.as_mut_ptr() as _), Some(&mut n)) } != ERROR_SUCCESS {
                continue;
            }
            data.truncate(n as usize);
            let u: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let path: String = crate::util::from_wide(&u);
            let mut path = path.trim().trim_matches('"').trim().to_string();
            if ty == REG_EXPAND_SZ {
                path = crate::startup::expand(&path);
            }
            if path.is_empty() || !Path::new(&path).is_file() {
                continue;
            }
            // app trong WindowsApps đã có trong shell:AppsFolder (AUMID); App Paths chỉ bổ sung app ngoài
            if is_windowsapps_path(&path) || is_junk_app_path(&sub) {
                continue;
            }
            let disk_name = crate::util::ver_str(Path::new(&path), "FileDescription")
                .map(|s| s.trim().to_string())
                .filter(|s| s.len() > 2 && !is_junk_shortcut(s) && !is_junk_app_path(s))
                .unwrap_or(name);
            if is_junk_app_path(&disk_name) {
                continue;
            }
            push_app(out, seen, AppEntry { name: disk_name, path, hint: "App Paths".into() });
        }
        unsafe {
            let _ = RegCloseKey(key);
        }
    }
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
        if ext != "lnk" {
            continue;
        }
        let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().trim().to_string()) else { continue };
        if stem.is_empty() || is_junk_shortcut(&stem) || is_doc_shortcut(&stem) {
            continue;
        }
        let hint = p
            .parent()
            .filter(|par| *par != root)
            .and_then(|par| par.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Start Menu".into());
        push_app(out, seen, AppEntry { name: stem, path: p.display().to_string(), hint });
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

    #[test]
    fn apps_folder_entries_build_shell_targets_and_skip_junk() {
        let e = apps_folder_app("Claude", "Claude_pzs8sxrjxfjjc!Claude").expect("app Store phải nhận");
        assert_eq!(e.name, "Claude");
        assert_eq!(e.path, r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude");
        assert_eq!(e.hint, "Microsoft Store");

        let e = apps_folder_app("Google Chrome", "Chrome").unwrap();
        assert_eq!(e.path, r"shell:AppsFolder\Chrome");
        assert_eq!(e.hint, "Windows");

        assert!(apps_folder_app("", "X").is_none());
        assert!(apps_folder_app("Claude", "").is_none());
        assert!(apps_folder_app("Uninstall Claude", "X").is_none());
    }

    #[test]
    fn app_paths_names_strip_exe_and_reject_junk() {
        assert_eq!(app_path_name("claude.exe").as_deref(), Some("claude"));
        assert_eq!(app_path_name("Code.exe").as_deref(), Some("Code"));
        assert_eq!(app_path_name("7-Zip").as_deref(), Some("7-Zip"));
        assert_eq!(app_path_name("notepad.EXE").as_deref(), Some("notepad"));
        assert_eq!(app_path_name("Ứng dụng.exe").as_deref(), Some("Ứng dụng"));
        assert_eq!(app_path_name("ệ.exe").as_deref(), Some("ệ"));
        assert_eq!(app_path_name("tiện ích.ExE").as_deref(), Some("tiện ích"));
        assert!(app_path_name(".exe").is_none());
        assert!(app_path_name("readme.exe").is_none());
        assert!(is_junk_app_path("claude-make-data-folder.exe"));
        assert!(is_junk_app_path("ms-teamsupdate.exe"));
        assert!(is_junk_app_path("TabTip.exe"));
        assert!(is_windowsapps_path(r"C:\Program Files\WindowsApps\Foo\Bar.exe"));
        assert!(is_doc_shortcut("Hướng dẫn.chm"));
        assert!(!is_doc_shortcut("Claude"));
    }

    #[test]
    fn shell_target_check_handles_vi_paths_without_panic() {
        assert!(!is_shell_target(r"C:\Tệp tin"));
        assert!(!is_shell_target(r"G:\Đồ án\báo cáo.docx"));
        assert!(!is_shell_target(""));
        assert!(!is_shell_target("shel"));
        assert!(is_shell_target("shell:AppsFolder\\Claude_x!Claude"));
        assert!(is_shell_target("SHELL:AppsFolder\\X"));
    }

    #[test]
    fn merge_prefers_appsfolder_before_app_paths_like_real_scan() {
        // Thứ tự thật: Start Menu → AppsFolder → App Paths (App Paths chỉ bổ sung)
        let base = vec![app("Google Chrome", r"C:\Start\Google Chrome.lnk", "Google Chrome")];
        let folder = vec![
            app("Google Chrome", r"shell:AppsFolder\Chrome", "Windows"),
            apps_folder_app("Dia", "Dia_t!Dia").unwrap(),
            apps_folder_app("Claude", "Claude_pzs8sxrjxfjjc!Claude").unwrap(),
        ];
        let paths = vec![
            app("dia", r"C:\Program Files\WindowsApps\Dia\Dia.exe", "App Paths"),
            app("claude", r"C:\Program Files\WindowsApps\Claude\Claude.exe", "App Paths"),
            app("7-Zip File Manager", r"G:\Programs\7-Zip\7zFM.exe", "App Paths"),
        ];
        let out = merge_app_sources(base, folder, paths);
        let find = |n: &str| out.iter().find(|a| a.name.eq_ignore_ascii_case(n)).unwrap();
        assert_eq!(find("Google Chrome").path, r"C:\Start\Google Chrome.lnk");
        assert_eq!(find("Dia").path, r"shell:AppsFolder\Dia_t!Dia", "AppsFolder phải thắng App Paths trùng tên");
        assert_eq!(find("Claude").path, r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude");
        assert!(find("7-Zip File Manager").path.ends_with("7zFM.exe"), "App Paths vẫn bổ sung app không có trong AppsFolder");
        assert_eq!(out.len(), 4);

        let hits = search("claude", &out);
        assert_eq!(hits[0].kind, HitKind::App);
        assert_eq!(hits[0].title, "Claude");
        assert_eq!(hits[0].payload, r"shell:AppsFolder\Claude_pzs8sxrjxfjjc!Claude");
    }

    #[test]
    fn source_hints_do_not_create_fake_matches() {
        let apps = vec![
            app("Foo", r"C:\Foo.exe", "App Paths"),
            app("Bar", r"C:\Bar.exe", "Windows"),
            app("Baz", r"shell:AppsFolder\Store!App", "Microsoft Store"),
        ];
        for q in ["app", "paths", "windows", "store"] {
            let hits = search(q, &apps);
            assert!(!hits.iter().any(|h| h.kind == HitKind::App), "không khớp nhãn nguồn khi gõ {q}");
        }
    }

    #[test]
    fn cached_apps_expire() {
        let raw = format!(r#"{{"saved_at":100,"apps":[{{"name":"Claude","path":"shell:AppsFolder\\Claude_x!Claude","hint":"Microsoft Store"}}]}}"#);
        let fresh = parse_cached_apps(Some(&raw), 100 + APPS_CACHE_TTL).unwrap();
        assert_eq!(fresh.len(), 1);
        assert!(parse_cached_apps(Some(&raw), 101 + APPS_CACHE_TTL).is_none(), "quá hạn thì bỏ cache");
        assert!(parse_cached_apps(Some("không phải json"), 100).is_none());
    }
}
