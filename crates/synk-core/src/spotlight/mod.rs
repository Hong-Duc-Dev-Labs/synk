//! Spotlight của S.ynk — lõi tìm kiếm nhanh (không giao diện):
//! - `parse_query`: tiền tố `=` (máy tính), `?` (tìm web), còn lại tự nhận.
//! - `search`: điều phối provider theo thứ tự: máy tính → hành động S.ynk → ứng dụng Start Menu
//!   → đường dẫn/tệp → URL → tìm web dự phòng.
//! - `matcher`: so khớp mờ + xếp hạng; `calc`: máy tính nội tuyến.
//! - `apps`: quét lối tắt Start Menu (một lần, cache) + vài app hệ thống; `shell_open`: mở bằng Windows.

pub mod bangs;
pub mod calc;
pub mod clip;
pub mod confirm;
pub mod emoji;
pub mod files;
pub mod hash;
pub mod icons;
pub mod layout;
pub mod matcher;
pub mod menu;
pub mod prefs;
pub mod quick;
pub mod snippets;
pub mod sysact;
pub mod uninstall;
pub mod widgets;
pub mod window;

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, LazyLock, Mutex};
use std::time::{Duration, Instant};

use crate::settings;
pub use bangs::SearchEngine;
pub use menu::{MenuItem, RowAction};

const MAX_ACTIONS: usize = 8;
/// Điểm lõi tối thiểu để một app/hành động khớp mạnh đứng trước thao tác nhanh trùng từ khoá.
const QUICK_CORE_PRIORITY_SCORE: i32 = 500;
const MAX_APPS: usize = 8;

/// Khoá cài đặt bật bộ gõ Telex trong ô tìm kiếm Spotlight (mặc định tắt).
pub const TELEX_KEY: &str = "spot_telex";

pub fn telex_enabled() -> bool {
    settings::setting(TELEX_KEY).as_deref() == Some("1")
}

pub fn set_telex(on: bool) {
    settings::set_setting(TELEX_KEY, if on { "1" } else { "0" });
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HitKind {
    Calc,
    Action,
    App,
    Url,
    Path,
    Web,
    /// mục lịch sử bộ nhớ tạm (payload = id mục)
    Clip,
    /// kết quả thao tác nhanh trên văn bản (payload = kết quả)
    Quick,
    /// đoạn ghi nhanh đã mở rộng (payload = văn bản)
    Snippet,
    /// lệnh tùy chỉnh đã mở rộng (payload = `cmd:`/`ps:` + lệnh)
    Command,
    /// tệp / thư mục từ chỉ mục tên (payload = đường dẫn đầy đủ)
    File,
    /// biểu tượng cảm xúc (payload = ký tự emoji)
    Emoji,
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
            Self::Clip => "Bộ nhớ tạm",
            Self::Quick => "Thao tác nhanh",
            Self::Snippet => "Đoạn ghi nhanh",
            Self::Command => "Lệnh tùy chỉnh",
            Self::File => "Tệp & thư mục",
            Self::Emoji => "Biểu tượng cảm xúc",
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Hit {
    pub kind: HitKind,
    pub title: String,
    pub subtitle: String,
    /// khoá icon cho giao diện (rỗng = giao diện tự vẽ chữ/viết tắt / icon app thật)
    pub icon: String,
    /// giá trị thực thi: đường dẫn app / id hành động / URL / kết quả máy tính
    pub payload: String,
    pub score: i32,
    /// mục đang được ghim yêu thích
    pub favorite: bool,
    /// bí danh người dùng đặt (hiện thẻ nhỏ trên dòng)
    pub alias: Option<String>,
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
    /// hành động phá huỷ (đăng xuất / khởi động lại / tắt máy) — phải xác nhận Enter lần nữa
    pub destructive: bool,
}

/// Hành động có sẵn của S.ynk (id được `crates/synk/src/spotlight.rs` thực thi).
pub const ACTIONS: &[ActionDef] = &[
    ActionDef { id: "cap-region", title: "Chụp vùng / cửa sổ", subtitle: "Chụp màn hình rồi vẽ chú thích, OCR", keywords: &["chup", "vung", "cua so", "screenshot", "capture", "region"], icon: "image", destructive: false },
    ActionDef { id: "cap-full", title: "Chụp toàn màn hình", subtitle: "Chụp màn đang có con trỏ, lưu & chép ngay", keywords: &["chup", "toan man", "full", "screenshot"], icon: "image", destructive: false },
    ActionDef { id: "rec", title: "Quay / dừng quay màn hình", subtitle: "Ghi video màn hình đang có con trỏ", keywords: &["quay", "video", "record", "screen"], icon: "pulse", destructive: false },
    ActionDef { id: "pick", title: "Hút màu màn hình", subtitle: "Chọn điểm, chép mã HEX", keywords: &["hut mau", "color", "pick", "hex"], icon: "palette", destructive: false },
    ActionDef { id: "home", title: "Mở Trang chủ S.ynk", subtitle: "Ổ USB, sức khoẻ ổ, chỉ số", keywords: &["trang chu", "home", "synk", "mo"], icon: "sparkle", destructive: false },
    ActionDef { id: "eject", title: "Tháo ổ an toàn", subtitle: "Màn tháo ổ & app đang giữ ổ", keywords: &["thao o", "eject", "usb", "an toan"], icon: "layers", destructive: false },
    ActionDef { id: "clean", title: "Dọn dẹp ổ C", subtitle: "Rác, bộ nhớ đệm, tự khởi động", keywords: &["don dep", "clean", "rac", "boost"], icon: "trash", destructive: false },
    ActionDef { id: "keys", title: "Hiện phím / chuột", subtitle: "Lớp phủ hiện phím tắt khi quay", keywords: &["hien phim", "keys", "keyboard", "mouse"], icon: "keyboard", destructive: false },
    ActionDef { id: "fonts", title: "Quản lý font", subtitle: "Font đã cài, cài / gỡ font", keywords: &["font", "quan ly font", "fonts"], icon: "font", destructive: false },
    ActionDef { id: "premiere", title: "Chuyển project Premiere", subtitle: "Pr 2022 ⇄ Pr 2026 (.prproj)", keywords: &["premiere", "prproj", "chuyen", "project"], icon: "repeat", destructive: false },
    ActionDef { id: "devices", title: "Thiết bị", subtitle: "Chuột, bàn phím, DAC, tai nghe, Bluetooth", keywords: &["thiet bi", "devices", "mouse", "dac", "bluetooth"], icon: "mouse", destructive: false },
    ActionDef { id: "settings", title: "Cài đặt S.ynk", subtitle: "Chung, lưu trữ, cập nhật, phím tắt", keywords: &["cai dat", "settings", "preferences"], icon: "gear", destructive: false },
    ActionDef { id: "save-folder", title: "Mở thư mục ảnh S.ynk", subtitle: "Ảnh / video đã chụp & quay", keywords: &["thu muc", "folder", "anh", "capture"], icon: "folder", destructive: false },
    ActionDef { id: "backup", title: "Sao lưu nhanh ổ USB", subtitle: "Chép thư mục nguồn đã chọn", keywords: &["sao luu", "backup"], icon: "cloud", destructive: false },
    // ---- hành động hệ thống (E)
    ActionDef { id: "lock", title: "Khoá máy", subtitle: "Khoá màn hình Windows (Win+L)", keywords: &["khoa may", "khoa man hinh", "lock", "lock screen", "khoa"], icon: "power", destructive: false },
    ActionDef { id: "sleep", title: "Ngủ máy", subtitle: "Đưa máy vào chế độ ngủ (standby)", keywords: &["ngu", "ngu may", "sleep", "standby", "suspend"], icon: "clock", destructive: false },
    ActionDef { id: "logoff", title: "Đăng xuất", subtitle: "Đăng xuất tài khoản Windows", keywords: &["dang xuat", "logoff", "log off", "sign out", "logout"], icon: "anchor", destructive: true },
    ActionDef { id: "restart", title: "Khởi động lại", subtitle: "Khởi động lại máy Windows", keywords: &["khoi dong lai", "restart", "reboot", "khoi dong"], icon: "repeat", destructive: true },
    ActionDef { id: "shutdown", title: "Tắt máy", subtitle: "Tắt nguồn máy Windows", keywords: &["tat may", "shutdown", "shut down", "tat nguon", "power off"], icon: "power", destructive: true },
    ActionDef { id: "recycle", title: "Dọn thùng rác", subtitle: "Làm trống Thùng rác Windows", keywords: &["don thung rac", "thung rac", "recycle", "recycle bin", "empty recycle bin", "don sach thung rac"], icon: "trash", destructive: true },
    ActionDef { id: "mute", title: "Bật/tắt tiếng", subtitle: "Tắt hoặc bật âm thanh hệ thống", keywords: &["tat tieng", "bat tieng", "mute", "unmute", "am thanh"], icon: "speaker", destructive: false },
    ActionDef { id: "screen-off", title: "Tắt màn hình", subtitle: "Tắt màn hình ngay (không khoá máy)", keywords: &["tat man hinh", "screen off", "turn off monitor", "monitor off", "tat man"], icon: "image", destructive: false },
    // ---- xếp cửa sổ đang dùng (H)
    ActionDef { id: "snap-left", title: "Xếp cửa sổ: nửa trái", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["trai", "left", "nua trai", "snap", "snap left", "snap trai", "chia doi", "1/2", "xep cua so", "xep trai", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-right", title: "Xếp cửa sổ: nửa phải", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["phai", "right", "nua phai", "snap", "snap right", "snap phai", "chia doi", "1/2", "xep cua so", "xep phai", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-top", title: "Xếp cửa sổ: nửa trên", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["tren", "top", "nua tren", "snap", "snap top", "snap tren", "xep cua so", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-bottom", title: "Xếp cửa sổ: nửa dưới", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["duoi", "bottom", "nua duoi", "snap", "snap bottom", "snap duoi", "xep cua so", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-tl", title: "Xếp cửa sổ: góc trên-trái", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["goc", "goc tren trai", "top left", "trai tren", "snap", "snap top left", "snap goc tren trai", "1/4", "xep cua so", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-tr", title: "Xếp cửa sổ: góc trên-phải", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["goc", "goc tren phai", "top right", "phai tren", "snap", "snap top right", "snap goc tren phai", "1/4", "xep cua so", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-bl", title: "Xếp cửa sổ: góc dưới-trái", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["goc", "goc duoi trai", "bottom left", "trai duoi", "snap", "snap bottom left", "snap goc duoi trai", "1/4", "xep cua so", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-br", title: "Xếp cửa sổ: góc dưới-phải", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["goc", "goc duoi phai", "bottom right", "phai duoi", "snap", "snap bottom right", "snap goc duoi phai", "1/4", "xep cua so", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-third-left", title: "Xếp cửa sổ: 1/3 trái", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["1/3", "1/3 trai", "trai", "left third", "phan ba trai", "snap", "snap 1/3 trai", "xep cua so", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-third-center", title: "Xếp cửa sổ: 1/3 giữa", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["1/3", "1/3 giua", "giua", "center third", "phan ba giua", "snap", "snap 1/3 giua", "xep cua so", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-third-right", title: "Xếp cửa sổ: 1/3 phải", subtitle: "Chia cửa sổ đang dùng trước khi mở Spotlight", keywords: &["1/3", "1/3 phai", "phai", "right third", "phan ba phai", "snap", "snap 1/3 phai", "xep cua so", "cua so"], icon: "expand", destructive: false },
    ActionDef { id: "snap-center", title: "Xếp cửa sổ: giữa (80%)", subtitle: "Đưa cửa sổ đang dùng về giữa màn hình, cỡ 80%", keywords: &["giua", "center", "centre", "chinh giua", "snap", "snap center", "snap giua", "xep cua so", "cua so"], icon: "expand", destructive: false },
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
    bangs::web_search_url_for(SearchEngine::Google, q)
}

fn calc_hit(h: calc::EvalHit) -> Hit {
    Hit {
        kind: HitKind::Calc,
        title: h.text.clone(),
        subtitle: format!("{} · Enter để chép kết quả", h.expr),
        icon: String::new(),
        payload: h.text,
        score: 10_000,
        favorite: false,
        alias: None,
    }
}

fn action_hit(a: &ActionDef, score: i32, favorite: bool, alias: Option<String>) -> Hit {
    Hit {
        kind: HitKind::Action,
        title: a.title.to_string(),
        subtitle: a.subtitle.to_string(),
        icon: a.icon.to_string(),
        payload: a.id.to_string(),
        score,
        favorite,
        alias,
    }
}

fn app_hit(a: &AppEntry, score: i32, favorite: bool, alias: Option<String>) -> Hit {
    let sub = if a.hint.is_empty() { "Ứng dụng".to_string() } else { format!("Ứng dụng · {}", a.hint) };
    Hit { kind: HitKind::App, title: a.name.clone(), subtitle: sub, icon: String::new(), payload: a.path.clone(), score, favorite, alias }
}

fn web_hit(q: &str, engine: SearchEngine) -> Hit {
    let q = q.trim();
    Hit {
        kind: HitKind::Web,
        title: format!("Tìm trên web: {q}"),
        subtitle: format!("{} · Enter để mở trình duyệt", engine.label()),
        icon: "cb-search".into(),
        payload: engine.search_url(q),
        score: 0,
        favorite: false,
        alias: None,
    }
}

fn bang_web_hit(b: bangs::BangMatch) -> Hit {
    Hit {
        kind: HitKind::Web,
        title: format!("Tìm trên {}: {}", b.label, b.query),
        subtitle: format!("{} · Enter để mở trình duyệt", b.label),
        icon: "cb-search".into(),
        payload: b.url,
        score: 0,
        favorite: false,
        alias: None,
    }
}

fn url_hit(url: String) -> Hit {
    Hit {
        kind: HitKind::Url,
        title: format!("Mở {url}"),
        subtitle: "Liên kết · Enter để mở trình duyệt".into(),
        icon: "cloud".into(),
        payload: url,
        score: 100,
        favorite: false,
        alias: None,
    }
}

fn path_title(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string())
}

/// Bối cảnh tìm kiếm: tuỳ chọn người dùng + mốc thời gian cho frecency + kho bộ nhớ tạm + chỉ mục tệp
/// + văn bản clipboard (cho thao tác nhanh / snippet dùng từ khoá đứng một mình). Mặc định rỗng = hành vi cũ.
#[derive(Clone, Copy, Default)]
pub struct SearchCtx<'a> {
    pub prefs: Option<&'a prefs::UserPrefs>,
    pub now: u64,
    pub clip: Option<&'a clip::ClipStore>,
    pub files_idx: Option<&'a [files::FileEntry]>,
    pub clip_text: Option<&'a str>,
}

static EMPTY_PREFS: LazyLock<prefs::UserPrefs> = LazyLock::new(prefs::UserPrefs::default);

/// Tìm kiếm thuần (không đụng đĩa) — dùng cho giao diện và unit test.
pub fn search(query: &str, apps: &[AppEntry]) -> Vec<Hit> {
    search_with(query, apps, None)
}

/// Như [`search`] nhưng thêm kết quả mở tệp/thư mục đã kiểm tra tồn tại (xem [`path_hit`]).
pub fn search_with(query: &str, apps: &[AppEntry], path: Option<Hit>) -> Vec<Hit> {
    search_with_telex(query, query, apps, path)
}

/// Như [`search_with`] cho ô tìm kiếm có bộ gõ Telex. `raw` là chuỗi phím thô, `typed` là chuỗi đã biến đổi.
/// Máy tính, đường dẫn, URL, tiền tố `=`/`?` và tìm web luôn dùng `raw`; app/hành động chấm cả hai lấy điểm cao hơn.
pub fn search_with_telex(raw: &str, typed: &str, apps: &[AppEntry], path: Option<Hit>) -> Vec<Hit> {
    search_ctx(raw, typed, apps, path, SearchCtx::default())
}

/// Tìm kiếm kèm tuỳ chọn người dùng (bí danh, yêu thích, ẩn, frecency, bangs, công cụ tìm web).
pub fn search_with_prefs(raw: &str, typed: &str, apps: &[AppEntry], path: Option<Hit>, prefs: &prefs::UserPrefs, now: u64) -> Vec<Hit> {
    search_ctx(raw, typed, apps, path, SearchCtx { prefs: Some(prefs), now, ..Default::default() })
}

/// Tìm kiếm đầy đủ cho giao diện: thêm lịch sử bộ nhớ tạm, chỉ mục tệp và văn bản clipboard.
pub fn search_full(
    raw: &str,
    typed: &str,
    apps: &[AppEntry],
    path: Option<Hit>,
    prefs: &prefs::UserPrefs,
    clip: Option<&clip::ClipStore>,
    files_idx: Option<&[files::FileEntry]>,
    clip_text: Option<&str>,
    now: u64,
) -> Vec<Hit> {
    search_ctx(raw, typed, apps, path, SearchCtx { prefs: Some(prefs), now, clip, files_idx, clip_text })
}

/// Truy vấn có cần đọc clipboard để dựng kết quả không (thao tác nhanh từ khoá đứng một mình,
/// snippet/lệnh dùng `{clip}`) — để giao diện chỉ đọc clipboard khi thật sự cần.
pub fn query_needs_clipboard(raw: &str, prefs: &prefs::UserPrefs) -> bool {
    if quick::needs_clipboard(raw) {
        return true;
    }
    for s in snippets::parse_snippets(&prefs.snippets) {
        if snippets::keyword_arg(raw, &s.keyword).is_some() && s.text.contains("{clip}") {
            return true;
        }
    }
    for c in snippets::parse_commands(&prefs.commands) {
        if snippets::keyword_arg(raw, &c.keyword).is_some() && c.command.contains("{clip}") {
            return true;
        }
    }
    false
}

/// Tra mục yêu thích theo khoá (dùng cho phím tắt Ctrl+1…9/0).
pub fn favorite_hit(key: &str, apps: &[AppEntry], prefs: &prefs::UserPrefs, now: u64) -> Option<Hit> {
    resolve_favorite_hit(key, apps, prefs, now)
}

fn resolve_favorite_hit(key: &str, apps: &[AppEntry], prefs: &prefs::UserPrefs, now: u64) -> Option<Hit> {
    let (kind, payload) = prefs::split_key(key)?;
    let alias = prefs.alias_for_key(key).map(String::from);
    let mut hit = match kind {
        "app" => {
            let a = apps.iter().find(|a| prefs::entry_key(HitKind::App, &a.path) == key)?;
            app_hit(a, 0, true, alias)
        }
        "action" => {
            let a = ACTIONS.iter().find(|a| prefs::entry_key(HitKind::Action, a.id) == key)?;
            action_hit(a, 0, true, alias)
        }
        "path" => Hit {
            kind: HitKind::Path,
            title: path_title(payload),
            subtitle: format!("Mở đường dẫn · {payload}"),
            icon: "folder".into(),
            payload: payload.to_string(),
            score: 0,
            favorite: true,
            alias,
        },
        "url" => {
            let mut h = url_hit(payload.to_string());
            h.favorite = true;
            h.alias = alias;
            h
        }
        _ => return None,
    };
    if prefs.is_hidden_key(key) {
        return None;
    }
    hit.favorite = true;
    hit.score = hit.score.saturating_add(prefs.frecency_boost_key(key, now));
    Some(hit)
}

/// Áp dụng yêu thích / ẩn / frecency cho kết quả dựng sẵn (đường dẫn, URL, web).
fn decorate_hit(mut hit: Hit, prefs: &prefs::UserPrefs, now: u64) -> Option<Hit> {
    let key = prefs::entry_key(hit.kind, &hit.payload);
    if prefs.is_hidden_key(&key) {
        return None;
    }
    if prefs.is_favorite_key(&key) {
        hit.favorite = true;
        hit.score = hit.score.saturating_add(prefs::FAVORITE_BOOST);
    }
    if hit.alias.is_none() {
        hit.alias = prefs.alias_for_key(&key).map(String::from);
    }
    hit.score = hit.score.saturating_add(prefs.frecency_boost_key(&key, now));
    Some(hit)
}

/// Kết quả khi ô tìm kiếm trống: phần "Yêu thích" (ghim) trước, rồi tới hành động S.ynk chưa ghim,
/// cuối cùng là mục bộ nhớ tạm đã ghim (nếu có).
fn empty_query_hits(apps: &[AppEntry], prefs: &prefs::UserPrefs, now: u64, clip: Option<&clip::ClipStore>) -> Vec<Hit> {
    let mut out: Vec<Hit> = Vec::new();
    for key in &prefs.favorites {
        if prefs.is_hidden_key(key) {
            continue;
        }
        if let Some(h) = resolve_favorite_hit(key, apps, prefs, now) {
            out.push(h);
        }
    }
    let mut regular = 0usize;
    for a in ACTIONS {
        let key = prefs::entry_key(HitKind::Action, a.id);
        if prefs.is_hidden_key(&key) || prefs.is_favorite_key(&key) {
            continue;
        }
        out.push(action_hit(a, 0, false, prefs.alias_for_key(&key).map(String::from)));
        regular += 1;
        if regular >= MAX_ACTIONS {
            break;
        }
    }
    if let Some(store) = clip {
        out.extend(clip_hits(store, "", now, 5));
    }
    out
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let head = s.get(..prefix.len())?;
    head.eq_ignore_ascii_case(prefix).then(|| &s[prefix.len()..])
}

fn file_stem_name(path: &str) -> String {
    Path::new(path).file_name().map(|n| n.to_string_lossy().to_string()).filter(|s| !s.is_empty()).unwrap_or_else(|| path.to_string())
}

fn clip_hit(e: &clip::ClipEntry, now: u64) -> Hit {
    let color = if e.kind == clip::ClipKind::Text { clip::detect_color_hex(&e.text) } else { None };
    let (icon, kind_txt) = match e.kind {
        clip::ClipKind::Text if color.is_some() => ("clip-color", "Màu"),
        clip::ClipKind::Text => ("clip-text", "Văn bản"),
        clip::ClipKind::Files => ("clip-files", "Tệp"),
        clip::ClipKind::Image => ("clip-image", "Ảnh"),
    };
    let title = match e.kind {
        clip::ClipKind::Text => quick::one_line_preview(&e.text, 80),
        clip::ClipKind::Files => {
            let first = e.files.first().map(|p| file_stem_name(p)).unwrap_or_default();
            if e.files.len() > 1 {
                format!("{first} (+{})", e.files.len() - 1)
            } else {
                first
            }
        }
        clip::ClipKind::Image => "Ảnh xem trước".to_string(),
    };
    let mut sub = String::new();
    if e.pinned {
        sub.push_str("★ Đã ghim · ");
    }
    sub.push_str(kind_txt);
    if e.kind == clip::ClipKind::Files {
        sub.push_str(&format!(" ({} tệp)", e.files.len()));
    }
    if let Some(_c) = color {
        // mã màu chính là tiêu đề; phụ đề ghi rõ để dễ nhận biết
        sub.push_str(&format!(" {}", title));
    }
    sub.push_str(" · ");
    sub.push_str(&clip::fmt_relative_time(e.time, now));
    sub.push_str(" · Enter để dán");
    Hit {
        kind: HitKind::Clip,
        title,
        subtitle: sub,
        icon: icon.to_string(),
        payload: e.id.clone(),
        score: 6000,
        favorite: e.pinned,
        alias: None,
    }
}

fn clip_hits(store: &clip::ClipStore, query: &str, now: u64, limit: usize) -> Vec<Hit> {
    store.search(query, limit).into_iter().map(|e| clip_hit(e, now)).collect()
}

fn file_hit(f: &files::FileEntry) -> Hit {
    let parent = files::parent_display(&f.path);
    let sub = if parent.is_empty() { if f.dir { "Thư mục".to_string() } else { "Tệp".to_string() } } else { format!("{} · {}", if f.dir { "Thư mục" } else { "Tệp" }, files::truncate_middle(&parent, 64)) };
    Hit { kind: HitKind::File, title: f.name.clone(), subtitle: sub, icon: if f.dir { "folder".into() } else { "file".into() }, payload: f.path.clone(), score: 100, favorite: false, alias: None }
}

fn file_hits(entries: &[files::FileEntry], query: &str, limit: usize) -> Vec<Hit> {
    files::search_entries(entries, query, limit).into_iter().map(file_hit).collect()
}

fn emoji_hits_from_query(q: &str, limit: usize) -> Vec<Hit> {
    emoji::search(q, limit)
        .into_iter()
        .map(|(e, s)| Hit {
            kind: HitKind::Emoji,
            title: emoji::alias_preview(e, 3),
            subtitle: "Biểu tượng cảm xúc · Enter để dán".to_string(),
            icon: String::new(),
            payload: e.ch.to_string(),
            score: 6000 + s,
            favorite: false,
            alias: None,
        })
        .collect()
}

fn truncate_utf8(s: &str, max_bytes: usize) -> String {
    if s.len() <= max_bytes {
        return s.to_string();
    }
    let mut end = max_bytes;
    while end > 0 && !s.is_char_boundary(end) {
        end -= 1;
    }
    s[..end].to_string()
}

/// Kết quả thao tác nhanh nếu truy vấn khớp từ khoá. Đối số gõ tay hiểu `\n`/`\t`/`\\`;
/// từ khoá đứng một mình dùng `clip_text` (rỗng/không có → không có kết quả). Kết quả rỗng bị bỏ.
fn quick_hits(raw: &str, clip_text: Option<&str>) -> Vec<Hit> {
    let Some((kind, arg)) = quick::detect(raw) else { return Vec::new() };
    let input = match arg {
        Some(a) => truncate_utf8(&quick::unescape_arg(&a), quick::MAX_INPUT_BYTES),
        None => match clip_text {
            Some(c) if !c.is_empty() => truncate_utf8(c, quick::MAX_INPUT_BYTES),
            _ => return Vec::new(),
        },
    };
    if input.is_empty() {
        return Vec::new();
    }
    let Ok(result) = quick::apply(kind, &input) else { return Vec::new() };
    if result.is_empty() {
        return Vec::new();
    }
    let preview = quick::one_line_preview(&result, 80);
    vec![Hit {
        kind: HitKind::Quick,
        title: preview,
        subtitle: format!("{} · Enter để chép / dán kết quả", kind.label()),
        icon: String::new(),
        payload: result,
        score: 5500,
        favorite: false,
        alias: None,
    }]
}

/// Đoạn ghi nhanh + lệnh tùy chỉnh khớp đúng từ khoá ở đầu truy vấn (tối đa 3 mỗi loại; trùng đúng từ khoá trước).
fn snippet_command_hits(raw: &str, prefs: &prefs::UserPrefs, clip_text: Option<&str>) -> Vec<Hit> {
    let clip = clip_text.unwrap_or("");
    let mut sn: Vec<(bool, usize, Hit)> = Vec::new();
    for (i, s) in snippets::parse_snippets(&prefs.snippets).into_iter().enumerate() {
        let Some(arg_opt) = snippets::keyword_arg(raw, &s.keyword) else { continue };
        let exact = arg_opt.is_none();
        let arg = arg_opt.unwrap_or_default();
        let expanded = snippets::expand_snippet(&s.text, &arg, clip);
        if expanded.is_empty() {
            continue;
        }
        let preview = quick::one_line_preview(&expanded.replace('\n', " ⏎ "), 72);
        sn.push((
            exact,
            i,
            Hit {
                kind: HitKind::Snippet,
                title: preview,
                subtitle: format!("Đoạn ghi nhanh «{}» · Enter để dán", s.keyword),
                icon: String::new(),
                payload: expanded,
                score: if exact { 8200 } else { 8000 },
                favorite: false,
                alias: None,
            },
        ));
    }
    sn.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut cm: Vec<(bool, usize, Hit)> = Vec::new();
    for (i, c) in snippets::parse_commands(&prefs.commands).into_iter().enumerate() {
        let Some(arg_opt) = snippets::keyword_arg(raw, &c.keyword) else { continue };
        let exact = arg_opt.is_none();
        let arg = arg_opt.unwrap_or_default();
        let expanded = snippets::expand_command(&c, &arg, clip);
        if expanded.is_empty() {
            continue;
        }
        let preview = quick::one_line_preview(&expanded, 64);
        cm.push((
            exact,
            i,
            Hit {
                kind: HitKind::Command,
                title: format!("Lệnh: {preview}"),
                subtitle: format!("{} · {} · Enter để chạy", c.shell.label(), if exact { "đúng từ khoá" } else { "có đối số" }),
                icon: String::new(),
                payload: snippets::encode_command_payload(c.shell, &expanded),
                score: if exact { 8100 } else { 7900 },
                favorite: false,
                alias: None,
            },
        ));
    }
    cm.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(&b.1)));
    let mut out: Vec<Hit> = sn.into_iter().take(3).map(|(_, _, h)| h).collect();
    out.extend(cm.into_iter().take(3).map(|(_, _, h)| h));
    out
}

fn search_ctx(raw: &str, typed: &str, apps: &[AppEntry], path: Option<Hit>, ctx: SearchCtx<'_>) -> Vec<Hit> {
    let parsed = parse_query(raw);
    let prefs = ctx.prefs.unwrap_or(&EMPTY_PREFS);
    let engine = prefs.engine;
    match parsed.mode {
        Mode::Web => {
            if parsed.body.is_empty() {
                return Vec::new();
            }
            return vec![web_hit(&parsed.body, engine)];
        }
        Mode::Calc => {
            if let Some(h) = calc::query(&format!("={}", parsed.body)) {
                return vec![calc_hit(h)];
            }
            return if parsed.body.is_empty() { Vec::new() } else { vec![web_hit(&parsed.body, engine)] };
        }
        Mode::Auto => {}
    }
    let q = parsed.body.as_str();
    if q.is_empty() {
        return empty_query_hits(apps, prefs, ctx.now, ctx.clip);
    }
    // Keyword do người dùng đặt (snippet/lệnh đúng từ khoá ở đầu hoặc quicklink `từkhoá nội dung`)
    // được ưu tiên hơn tiền tố nội bộ `f `/`cb ` — nếu không có mới dùng tiền tố ép chế độ.
    let snippet_hits = snippet_command_hits(raw, prefs, ctx.clip_text);
    let user_quicklink = bangs::parse_bang(raw.trim_start(), &prefs.quicklinks);
    let user_prio = !snippet_hits.is_empty() || user_quicklink.is_some();
    // Tiền tố ép chế độ (dùng chuỗi thô, an toàn Telex): `cb ` chỉ lịch sử bộ nhớ tạm, `f ` chỉ tệp theo tên.
    if !user_prio {
        let raw_start = raw.trim_start();
        if let Some(rest) = strip_prefix_ci(raw_start, "cb ") {
            let qq = rest.trim();
            if qq.is_empty() {
                return Vec::new();
            }
            return match ctx.clip {
                Some(store) => clip_hits(store, qq, ctx.now, 8),
                None => Vec::new(),
            };
        }
        if let Some(rest) = strip_prefix_ci(raw_start, "f ") {
            let qq = rest.trim();
            if qq.is_empty() {
                return Vec::new();
            }
            return match ctx.files_idx {
                Some(idx) => file_hits(idx, qq, 8),
                None => Vec::new(),
            };
        }
    }
    // Biểu tượng cảm xúc `:từkhoá` — chỉ khi khớp; `:` đơn độc / lạ rơi xuống tìm kiếm thường.
    if let Some(eq) = emoji::parse_colon_query(raw) {
        let eh = emoji_hits_from_query(eq, 8);
        if !eh.is_empty() {
            return eh;
        }
    }
    // Bang / quicklink ở đầu truy vấn: một kết quả Web rõ ràng, Enter mở thẳng URL tìm kiếm.
    if let Some(b) = bangs::parse_bang(q, &prefs.quicklinks) {
        return vec![bang_web_hit(b)];
    }
    let qt = typed.trim();
    let qt = if qt.is_empty() { q } else { qt };

    let mut out: Vec<Hit> = Vec::new();

    // 1. máy tính nội tuyến
    if let Some(c) = calc::query(q) {
        out.push(calc_hit(c));
    }
    let calc_prefix = out.len();

    let best2 = |title: &str, extras: &[&str]| -> Option<i32> {
        let a = matcher::score_fields(q, title, extras);
        let b = if qt == q { None } else { matcher::score_fields(qt, title, extras) };
        a.into_iter().chain(b).max()
    };
    let alias_score = |key: &str| -> Option<i32> {
        let al = prefs.alias_for_key(key)?;
        let a = prefs::alias_match_score(q, al);
        let b = if qt == q { None } else { prefs::alias_match_score(qt, al) };
        a.into_iter().chain(b).max()
    };

    // 2. hành động S.ynk
    let mut acts: Vec<(i32, &ActionDef, Option<String>, bool)> = ACTIONS
        .iter()
        .filter_map(|a| {
            let key = prefs::entry_key(HitKind::Action, a.id);
            if prefs.is_hidden_key(&key) {
                return None;
            }
            let mut extras: Vec<&str> = Vec::with_capacity(a.keywords.len() + 1);
            extras.push(a.subtitle);
            extras.extend_from_slice(a.keywords);
            let name = best2(a.title, &extras);
            let al = alias_score(&key);
            let mut s = match (name, al) {
                (Some(x), Some(y)) => x.max(y),
                (Some(x), None) => x,
                (None, Some(y)) => y,
                (None, None) => return None,
            };
            let fav = prefs.is_favorite_key(&key);
            if fav {
                s = s.saturating_add(prefs::FAVORITE_BOOST);
            }
            s = s.saturating_add(prefs.frecency_boost_key(&key, ctx.now));
            Some((s, a, prefs.alias_for_key(&key).map(String::from), fav))
        })
        .collect();
    // sắp ổn định: điểm bằng nhau giữ thứ tự trong ACTIONS
    acts.sort_by(|a, b| b.0.cmp(&a.0));
    let acts: Vec<Hit> = acts.into_iter().take(MAX_ACTIONS).map(|(s, a, al, fav)| action_hit(a, s, fav, al)).collect();

    // 3. ứng dụng Start Menu
    let mut apps_hit: Vec<(i32, &AppEntry, Option<String>, bool)> = apps
        .iter()
        .filter_map(|a| {
            let key = prefs::entry_key(HitKind::App, &a.path);
            if prefs.is_hidden_key(&key) {
                return None;
            }
            // nhãn nguồn ("App Paths", "Windows", "Microsoft Store") chỉ để hiển thị, không đưa vào so khớp
            let hints: Vec<&str> = if matches!(a.hint.as_str(), "App Paths" | "Windows" | "Microsoft Store" | "Start Menu") {
                Vec::new()
            } else {
                vec![a.hint.as_str()]
            };
            let name = best2(&a.name, &hints);
            let al = alias_score(&key);
            let mut s = match (name, al) {
                (Some(x), Some(y)) => x.max(y),
                (Some(x), None) => x,
                (None, Some(y)) => y,
                (None, None) => return None,
            };
            let fav = prefs.is_favorite_key(&key);
            if fav {
                s = s.saturating_add(prefs::FAVORITE_BOOST);
            }
            s = s.saturating_add(prefs.frecency_boost_key(&key, ctx.now));
            Some((s, a, prefs.alias_for_key(&key).map(String::from), fav))
        })
        .collect();
    apps_hit.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.len().cmp(&b.1.name.len())).then_with(|| a.1.name.cmp(&b.1.name)));
    let apps: Vec<Hit> = apps_hit.into_iter().take(MAX_APPS).map(|(s, a, al, fav)| app_hit(a, s, fav, al)).collect();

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

    // 3b. thao tác nhanh + đoạn ghi nhanh + lệnh tùy chỉnh (chỉ theo đúng từ khoá ở đầu):
    // - snippet/lệnh do người dùng đặt đúng từ khoá đứng đầu (sau calc) để Enter luôn chạy được;
    // - thao tác nhanh đứng trước app/hành động khớp mờ yếu (vd "hoa" không bị "Khoá máy" cướp),
    //   nhưng vẫn sau app khớp mạnh (đầu tên/đúng tên) để không lấn tìm app thường.
    let core = out.split_off(calc_prefix);
    let quick = quick_hits(raw, ctx.clip_text);
    out.extend(snippet_hits);
    let strong_core = core.iter().any(|h| h.score >= QUICK_CORE_PRIORITY_SCORE);
    if strong_core {
        out.extend(core);
        out.extend(quick);
    } else {
        out.extend(quick);
        out.extend(core);
    }
    // 3c. lịch sử bộ nhớ tạm (nội dung / tên tệp, bỏ dấu, ghim trước)
    if let Some(store) = ctx.clip {
        out.extend(clip_hits(store, q, ctx.now, 6));
    }
    // 3d. tệp / thư mục theo tên (tối đa 5, không lấn app / hành động / máy tính)
    if let Some(idx) = ctx.files_idx {
        if !idx.is_empty() {
            out.extend(file_hits(idx, q, files::MAX_SEARCH_HITS));
        }
    }

    // 4. đường dẫn có thật (nếu có) hoặc URL gõ nhanh — luôn dùng chuỗi thô
    let mut had_path = false;
    if let Some(p) = path {
        if let Some(h) = decorate_hit(p, prefs, ctx.now) {
            out.push(h);
            had_path = true;
        }
    }
    if !had_path {
        if let Some(u) = url_like(q) {
            if let Some(h) = decorate_hit(url_hit(u), prefs, ctx.now) {
                out.push(h);
                return out;
            }
        }
        // 5. tìm web dự phòng — luôn có cho câu gõ tự do (chuỗi thô)
        if let Some(h) = decorate_hit(web_hit(q, engine), prefs, ctx.now) {
            out.push(h);
        }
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
        favorite: false,
        alias: None,
    })
}

pub(crate) fn is_shell_target(target: &str) -> bool {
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

fn load_cached_apps_checked() -> Option<Vec<AppEntry>> {
    let raw = std::fs::read_to_string(apps_cache_path()).ok();
    parse_cached_apps(raw.as_deref(), now_secs())
}

fn parse_cached_apps(raw: Option<&str>, now: u64) -> Option<Vec<AppEntry>> {
    let c: AppsCache = serde_json::from_str(raw?).ok()?;
    if now.saturating_sub(c.saved_at) > APPS_CACHE_TTL {
        return None;
    }
    Some(c.apps.into_iter().filter(cached_entry_ok).collect())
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

/// Khoảng cách tối thiểu giữa 2 lần quét lại toàn bộ AppsFolder khi mở Spotlight.
const APPS_REFRESH: Duration = Duration::from_secs(10 * 60);

static SCANNING: AtomicBool = AtomicBool::new(false);
static LAST_SCAN: LazyLock<Mutex<Instant>> = LazyLock::new(|| Mutex::new(Instant::now()));

struct ScanGuard;
impl Drop for ScanGuard {
    fn drop(&mut self) {
        SCANNING.store(false, Ordering::SeqCst);
    }
}

fn try_scan_guard() -> Option<ScanGuard> {
    SCANNING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).ok().map(|_| ScanGuard)
}

fn mark_scanned() {
    *LAST_SCAN.lock().unwrap_or_else(|e| e.into_inner()) = Instant::now();
}

fn scan_is_stale() -> bool {
    LAST_SCAN.lock().unwrap_or_else(|e| e.into_inner()).elapsed() >= APPS_REFRESH
}

/// Quét nền AppsFolder (single-flight): lỗi hoặc dở dang thì không ghi đè cache/danh sách cũ.
fn spawn_apps_scan(force: bool) {
    if !force && !scan_is_stale() {
        return;
    }
    let Some(guard) = try_scan_guard() else { return };
    let _ = std::thread::Builder::new().name("synk-apps".into()).spawn(move || {
        let _guard = guard;
        let (slow, complete) = scan_apps_folder_only();
        mark_scanned();
        if !complete || slow.is_empty() {
            return;
        }
        save_cached_apps(&slow);
        // dựng lại danh sách sạch từ nguồn tươi rồi gộp: Start Menu → AppsFolder → App Paths
        let base = scan_start_system();
        let paths = scan_app_paths_only();
        let merged = merge_app_sources(base, slow, paths);
        *APPS.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(merged);
        APPS_COMPLETE.store(true, Ordering::SeqCst);
    });
}

/// Gọi khi mở Spotlight: nếu lần quét trước đã quá hạn (~10 phút) thì quét lại ở luồng nền (không trùng lần quét).
pub fn refresh_apps_if_stale() {
    if scan_is_stale() {
        spawn_apps_scan(true);
    }
}

/// Đánh dấu snapshot `APPS` hiện tại đã gồm đủ nguồn AppsFolder (cache còn hạn hoặc quét nền xong).
static APPS_COMPLETE: AtomicBool = AtomicBool::new(false);

static APPS: LazyLock<Mutex<Arc<Vec<AppEntry>>>> = LazyLock::new(|| {
    // nạp nhanh: Start Menu + app hệ thống + cache AppsFolder lần trước, App Paths bổ sung sau cùng
    let (fast, complete) = scan_apps_fast(true);
    APPS_COMPLETE.store(complete, Ordering::SeqCst);
    let fast = Arc::new(fast);
    spawn_apps_scan(true);
    Mutex::new(fast)
});

/// Danh sách ứng dụng đã cache (Start Menu + app hệ thống + AppsFolder + App Paths).
/// Trả `Arc` rẻ để giữ ảnh chụp ổn định trong lúc Spotlight mở.
pub fn apps() -> Arc<Vec<AppEntry>> {
    APPS.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// Ảnh chụp danh sách app kèm cờ đã đầy đủ nguồn AppsFolder hay chưa.
/// Dùng cho việc dọn mục ẩn: snapshot nhanh lúc khởi động chưa có cache/quét nền xong
/// có thể thiếu app Store/MSIX nên không được coi là đã gỡ.
pub fn apps_snapshot() -> (Arc<Vec<AppEntry>>, bool) {
    let a = apps();
    (a, APPS_COMPLETE.load(Ordering::SeqCst))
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

fn scan_apps_fast(with_cache: bool) -> (Vec<AppEntry>, bool) {
    let base = scan_start_system();
    let cached = if with_cache { load_cached_apps_checked() } else { None };
    let complete = cached.is_some();
    let folder = cached.unwrap_or_default();
    let paths = scan_app_paths_only();
    (merge_app_sources(base, folder, paths), complete)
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
/// Trả cờ hoàn tất (false = lỗi COM hoặc chạm giới hạn → không được ghi đè cache/danh sách cũ).
fn scan_apps_folder_only() -> (Vec<AppEntry>, bool) {
    let mut out: Vec<AppEntry> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let complete = scan_apps_folder(&mut out, &mut seen);
    (out, complete)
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

fn is_http_url(s: &str) -> bool {
    let l = s.trim_start().to_ascii_lowercase();
    l.starts_with("http://") || l.starts_with("https://")
}

/// Chuỗi (kể cả đường dẫn cache cũ `shell:AppsFolder\https://…`) có chứa link web http(s).
fn has_web_url(s: &str) -> bool {
    let l = s.to_ascii_lowercase();
    l.contains("http://") || l.contains("https://")
}

/// URI có scheme (`steam://`, `com.epicgames.launcher://`, `https://`…) — không phải đường dẫn tệp.
pub(crate) fn has_uri_scheme(s: &str) -> bool {
    let s = s.trim();
    let Some((scheme, _)) = s.split_once("://") else { return false };
    !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

/// Một mục trong shell:AppsFolder → AppEntry (mở bằng `explorer shell:AppsFolder\<AUMID>`).
/// Bỏ tài liệu (.chm/.url/.pdf…) và liên kết http(s); giữ URI game (`steam://`, `com.epicgames.launcher://`…).
fn apps_folder_app(name: &str, parsing: &str) -> Option<AppEntry> {
    let name = name.trim();
    let parsing = parsing.trim();
    if name.is_empty() || parsing.is_empty() || is_junk_shortcut(name) {
        return None;
    }
    if is_http_url(name) || is_http_url(parsing) || is_doc_shortcut(name) || is_doc_shortcut(parsing) {
        return None;
    }
    let hint = if parsing.contains('!') { "Microsoft Store" } else { "Windows" };
    let path = if has_uri_scheme(parsing) { parsing.to_string() } else { format!(r"shell:AppsFolder\{parsing}") };
    Some(AppEntry { name: name.to_string(), path, hint: hint.into() })
}

/// Đọc tệp `.url` của Start Menu: chỉ nhận liên kết không phải http(s) (steam://, com.epicgames.launcher://…).
fn parse_url_shortcut(contents: &str) -> Option<String> {
    for line in contents.trim_start_matches('\u{feff}').lines() {
        let Some((k, v)) = line.split_once('=') else { continue };
        if !k.trim().eq_ignore_ascii_case("url") {
            continue;
        }
        let u = v.trim().trim_matches('"');
        if u.is_empty() || is_http_url(u) || !has_uri_scheme(u) {
            return None;
        }
        return Some(u.to_string());
    }
    None
}

fn read_url_shortcut(path: &Path) -> Option<String> {
    let bytes = std::fs::read(path).ok()?;
    parse_url_shortcut(&String::from_utf8_lossy(&bytes))
}

fn cached_entry_ok(e: &AppEntry) -> bool {
    !(has_web_url(&e.name) || has_web_url(&e.path) || is_doc_shortcut(&e.name) || is_doc_shortcut(&e.path))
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

/// Khoá App Paths kiểu helper/updater/askpass… không phải app người dùng muốn mở.
/// Khớp nguyên từ / hậu tố rõ ràng để không loại nhầm Proxyman, Plex Media Server.
fn is_junk_app_path(key_or_name: &str) -> bool {
    let raw = key_or_name.trim().to_ascii_lowercase();
    let s = raw.strip_suffix(".exe").unwrap_or(&raw).trim();
    if s.is_empty() {
        return false;
    }
    let compact: String = s.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
    const EXACT: &[&str] = &[
        "setup",
        "install",
        "installer",
        "update",
        "updater",
        "helper",
        "server",
        "proxy",
        "askpass",
        "tabtip",
        "winget",
        "crash",
        "crashpad",
        "crashreporter",
        "elevation",
        "makedatafolder",
        "windowsinstaller",
    ];
    if EXACT.contains(&compact.as_str()) {
        return true;
    }
    let tokens: Vec<&str> = s.split(|c: char| !c.is_ascii_alphanumeric()).filter(|t| !t.is_empty()).collect();
    const TOKEN_JUNK: &[&str] = &["updater", "helper", "askpass", "proxy", "tabtip", "winget", "crashpad", "crashreporter", "elevation"];
    if tokens.iter().any(|t| TOKEN_JUNK.contains(t)) {
        return true;
    }
    ["update", "helper", "askpass", "install", "installer", "setup", "make-data-folder"].iter().any(|u| s.ends_with(u))
}

fn is_doc_shortcut(stem: &str) -> bool {
    let s = stem.trim().to_ascii_lowercase();
    [".chm", ".url", ".pdf", ".htm", ".html", ".txt", ".doc", ".docx", ".xls", ".xlsx", ".ppt", ".pptx", ".rtf", ".md", ".csv"]
        .iter()
        .any(|e| s.ends_with(e))
}

/// Tên hiển thị gọn cho App Paths: viết hoa chữ đầu nếu khoá viết thường (`claude` → `Claude`).
fn display_app_name(name: &str) -> String {
    if name.chars().any(|c| c.is_uppercase()) {
        return name.to_string();
    }
    let mut chars = name.chars();
    match chars.next() {
        Some(c) => c.to_uppercase().chain(chars).collect(),
        None => name.to_string(),
    }
}

/// Giới hạn an toàn khi duyệt shell:AppsFolder (máy nhiều app vẫn đủ; vượt giới hạn = chưa hoàn tất).
const APPS_FOLDER_CAP: usize = 5000;

/// Duyệt tới khi `step` trả `Ok(false)` (hết danh sách). `Err` (lỗi COM) hoặc chạm
/// giới hạn an toàn đều trả `false` = chưa hoàn tất, để không ghi đè cache cũ bằng danh sách dở.
fn drain_until_end(mut step: impl FnMut() -> Result<bool, ()>) -> bool {
    for _ in 0..APPS_FOLDER_CAP {
        match step() {
            Ok(true) => {}
            Ok(false) => return true,
            Err(()) => return false,
        }
    }
    false
}

/// Liệt kê shell:AppsFolder qua COM (IShellItem › IEnumShellItems), không spawn PowerShell.
/// Trả `true` nếu duyệt hết danh sách (không lỗi COM, không chạm giới hạn an toàn).
fn scan_apps_folder(out: &mut Vec<AppEntry>, seen: &mut HashSet<String>) -> bool {
    use windows::core::PWSTR;
    use windows::Win32::System::Com::{CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::UI::Shell::{BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, SHGetKnownFolderItem, SIGDN_NORMALDISPLAY, SIGDN_PARENTRELATIVEPARSING};
    unsafe {
        let co = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let inited = co.is_ok();
        let mut finished = false;
        let res = (|| -> windows::core::Result<()> {
            let folder: IShellItem = SHGetKnownFolderItem(&FOLDERID_AppsFolder, Default::default(), None)?;
            let en: IEnumShellItems = folder.BindToHandler(None, &BHID_EnumItems)?;
            let name_of = |it: &IShellItem, sig| -> Option<String> {
                let p: PWSTR = it.GetDisplayName(sig).ok()?;
                let s = p.to_string().ok();
                CoTaskMemFree(Some(p.0 as _));
                s
            };
            finished = drain_until_end(|| {
                let mut items: [Option<IShellItem>; 1] = [None];
                let mut got = 0u32;
                if en.Next(&mut items, Some(&mut got)).is_err() {
                    return Err(());
                }
                if got == 0 {
                    return Ok(false);
                }
                let Some(it) = items[0].take() else { return Ok(true) };
                let name = name_of(&it, SIGDN_NORMALDISPLAY).unwrap_or_default();
                let parsing = name_of(&it, SIGDN_PARENTRELATIVEPARSING).unwrap_or_default();
                if let Some(e) = apps_folder_app(&name, &parsing) {
                    push_app(out, seen, e);
                }
                Ok(true)
            });
            Ok(())
        })();
        let complete = res.is_ok() && finished;
        if inited {
            CoUninitialize();
        }
        complete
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
            // dùng tên khoá (không dùng FileDescription) để không gộp nhầm hoặc trùng ("Electron", "Microsoft Word" + "Word")
            let disk_name = display_app_name(&name);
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
        if ext != "lnk" && ext != "url" {
            continue;
        }
        let Some(stem) = p.file_stem().map(|s| s.to_string_lossy().trim().to_string()) else { continue };
        if stem.is_empty() || is_junk_shortcut(&stem) || (ext == "lnk" && is_doc_shortcut(&stem)) {
            continue;
        }
        let hint = p
            .parent()
            .filter(|par| *par != root)
            .and_then(|par| par.file_name())
            .map(|n| n.to_string_lossy().to_string())
            .unwrap_or_else(|| "Start Menu".into());
        if ext == "url" {
            let Some(url) = read_url_shortcut(&p) else { continue };
            push_app(out, seen, AppEntry { name: stem, path: url, hint });
        } else {
            push_app(out, seen, AppEntry { name: stem, path: p.display().to_string(), hint });
        }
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
            favorite: false,
            alias: None,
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

        // tài liệu và liên kết web bị loại
        assert!(apps_folder_app("Inno Setup Documentation", r"C:\App\ISetup.chm").is_none());
        assert!(apps_folder_app("Inno Setup FAQ", r"C:\App\isfaq.url").is_none());
        assert!(apps_folder_app("7-Zip Help", r"G:\Programs\7-Zip\7-zip.chm").is_none());
        assert!(apps_folder_app("Some site", "https://example.com").is_none());
        assert!(apps_folder_app("https://example.com", "X").is_none());
        // link game/URI giữ nguyên và mở thẳng, không bọc shell:AppsFolder
        let e = apps_folder_app("Dota 2", "steam://rungameid/570").expect("giữ link Steam");
        assert_eq!(e.path, "steam://rungameid/570");
        let e = apps_folder_app("Fortnite", "com.epicgames.launcher://apps/Fortnite").expect("giữ link Epic");
        assert_eq!(e.path, "com.epicgames.launcher://apps/Fortnite");
    }

    #[test]
    fn url_shortcuts_keep_game_schemes_and_drop_web_links() {
        assert_eq!(parse_url_shortcut("[InternetShortcut]\r\nURL=steam://rungameid/570\r\n").as_deref(), Some("steam://rungameid/570"));
        assert_eq!(
            parse_url_shortcut("\u{feff}[InternetShortcut]\nURL=com.epicgames.launcher://apps/abc\n").as_deref(),
            Some("com.epicgames.launcher://apps/abc")
        );
        assert!(parse_url_shortcut("[InternetShortcut]\nURL=https://example.com\n").is_none());
        assert!(parse_url_shortcut("[InternetShortcut]\nURL=http://example.com\n").is_none());
        assert!(parse_url_shortcut("[InternetShortcut]\nURL=\n").is_none());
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
        assert!(is_junk_app_path("claude-ssh-askpass.exe"));
        assert!(is_junk_app_path("TabTip.exe"));
        assert!(is_junk_app_path("setup.exe"));
        assert!(!is_junk_app_path("Proxyman.exe"), "không khớp chuỗi con 'proxy'");
        assert!(!is_junk_app_path("Plex Media Server.exe"), "không loại app có chữ Server trong tên");
        assert!(is_windowsapps_path(r"C:\Program Files\WindowsApps\Foo\Bar.exe"));
        assert!(is_doc_shortcut("Hướng dẫn.chm"));
        assert!(!is_doc_shortcut("Claude"));
        assert_eq!(display_app_name("claude"), "Claude");
        assert_eq!(display_app_name("7zFM"), "7zFM");
    }

    #[test]
    fn telex_spotlight_uses_raw_for_calc_url_path_web_and_both_for_apps() {
        let apps = vec![
            app("Microsoft Outlook", r"C:\Start\Outlook.lnk", "Outlook"),
            app("Google Classroom", r"C:\Start\Classroom.lnk", "Classroom"),
            app("Microsoft Word", r"C:\Start\Word.lnk", "Word"),
        ];
        // word: gõ Telex có thể thành "wỏd" nhưng vẫn khớp app nhờ chấm cả chuỗi thô
        let typed = crate::telex::typed_from_raw("word");
        let hits = search_with_telex("word", &typed, &apps, None);
        assert!(hits.iter().any(|h| h.kind == HitKind::App && h.title == "Microsoft Word"), "phải tìm thấy Word: {hits:?}");

        // outlook -> gõ Telex ra "outlôk" nhưng vẫn khớp app nhờ chấm cả chuỗi thô
        let typed = crate::telex::typed_from_raw("outlook");
        assert_ne!(typed, "outlook");
        let hits = search_with_telex("outlook", &typed, &apps, None);
        assert!(hits.iter().any(|h| h.kind == HitKind::App && h.title == "Microsoft Outlook"), "phải tìm thấy Outlook: {hits:?}");

        // class -> "clas" (một s bị phím dấu) nhưng vẫn khớp Classroom nhờ chuỗi thô
        let typed = crate::telex::typed_from_raw("class");
        assert_eq!(typed, "clas");
        let hits = search_with_telex("class", &typed, &apps, None);
        assert_eq!(hits.iter().find(|h| h.kind == HitKind::App).map(|h| h.title.as_str()), Some("Google Classroom"));

        // boss.com: domain dùng chuỗi thô, không mở nhầm bos.com
        let typed = crate::telex::typed_from_raw("boss.com");
        let hits = search_with_telex("boss.com", &typed, &apps, None);
        let url = hits.iter().find(|h| h.kind == HitKind::Url).expect("phải nhận ra URL");
        assert_eq!(url.payload, "https://boss.com");

        // cos(0) / abs(-3): máy tính dùng chuỗi thô
        let typed = crate::telex::typed_from_raw("cos(0)");
        let hits = search_with_telex("cos(0)", &typed, &apps, None);
        assert_eq!(hits[0].kind, HitKind::Calc);
        assert_eq!(hits[0].payload, "1");
        let typed = crate::telex::typed_from_raw("abs(-3)");
        let hits = search_with_telex("abs(-3)", &typed, &apps, None);
        assert_eq!(hits[0].kind, HitKind::Calc);
        assert_eq!(hits[0].payload, "3");

        // tiền tố = / ? dùng chuỗi thô
        let hits = search_with_telex("=cos(0)", "=có(0)", &apps, None);
        assert_eq!(hits[0].kind, HitKind::Calc);
        assert_eq!(hits[0].payload, "1");
        let hits = search_with_telex("?boss.com", "?bos.com", &apps, None);
        assert_eq!(hits[0].kind, HitKind::Web);
        assert!(hits[0].payload.contains("q=boss.com"));
        assert!(!hits[0].payload.contains("bos.com"));

        // C:\Users: đường dẫn dùng chuỗi thô
        if Path::new(r"C:\Users").exists() {
            let raw = r"C:\Users";
            let typed = crate::telex::typed_from_raw(raw);
            let hits = search_with_telex(raw, &typed, &apps, path_hit(raw));
            let p = hits.iter().find(|h| h.kind == HitKind::Path).expect("phải nhận ra đường dẫn");
            assert_eq!(p.payload, r"C:\Users");
        }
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
    fn folder_drain_completes_past_1000_and_stops_on_error_or_cap() {
        let mut n = 0usize;
        assert!(drain_until_end(|| {
            n += 1;
            Ok(n < 1500)
        }));
        assert_eq!(n, 1500);

        let mut n = 0usize;
        assert!(!drain_until_end(|| {
            n += 1;
            if n == 1501 {
                Err(())
            } else {
                Ok(true)
            }
        }));
        assert_eq!(n, 1501, "lỗi COM → chưa hoàn tất");

        let mut n = 0usize;
        assert!(!drain_until_end(|| {
            n += 1;
            Ok(true)
        }));
        assert_eq!(n, APPS_FOLDER_CAP, "chạm giới hạn an toàn → chưa hoàn tất");
    }

    #[test]
    fn alias_exact_and_prefix_rank_first_but_no_subsequence() {
        let apps = vec![
            app("Alpha", r"C:\Start\Alpha.lnk", "Start Menu"),
            app("Xylophone", r"C:\Start\Xylophone.lnk", "Start Menu"),
        ];
        let mut p = prefs::UserPrefs::default();
        let key = prefs::entry_key(HitKind::App, r"C:\Start\Alpha.lnk");
        p.set_alias_key(&key, "xylo");

        // gõ đúng bí danh → Alpha đứng đầu dù Xylophone khớp tên
        let hits = search_with_prefs("xylo", "xylo", &apps, None, &p, 1000);
        assert_eq!(hits[0].title, "Alpha");
        assert!(hits[0].score >= prefs::ALIAS_EXACT_SCORE);
        assert_eq!(hits[0].alias.as_deref(), Some("xylo"));

        // gõ đầu bí danh → vẫn đứng trên khớp tên thường
        let hits = search_with_prefs("xy", "xy", &apps, None, &p, 1000);
        assert_eq!(hits[0].title, "Alpha");
        assert!(hits[0].score >= prefs::ALIAS_PREFIX_BASE - 400);

        // dãy con rời rạc của bí danh KHÔNG khớp
        let hits = search_with_prefs("xl", "xl", &apps, None, &p, 1000);
        assert!(!hits.iter().any(|h| h.kind == HitKind::App && h.title == "Alpha"), "{hits:?}");

        // tên app không có bí danh vẫn hiện tag khi có bí danh
        let hits = search_with_prefs("alpha", "alpha", &apps, None, &p, 1000);
        let a = hits.iter().find(|h| h.title == "Alpha").unwrap();
        assert_eq!(a.alias.as_deref(), Some("xylo"));
    }

    #[test]
    fn favorites_show_first_when_empty_and_boost_matching_queries() {
        let apps = vec![
            app("Demo A", r"C:\Start\Demo A.lnk", "Start Menu"),
            app("Demo B", r"C:\Start\Demo B.lnk", "Start Menu"),
        ];
        let mut p = prefs::UserPrefs::default();
        let ka = prefs::entry_key(HitKind::App, r"C:\Start\Demo A.lnk");
        let kb = prefs::entry_key(HitKind::Action, "backup");
        assert!(p.toggle_favorite_key(&ka));
        assert!(p.toggle_favorite_key(&kb));

        // truy vấn trống: Yêu thích đứng đầu, theo thứ tự ghim; hành động đã ghim không lặp lại
        let hits = search_with_prefs("", "", &apps, None, &p, 1000);
        assert_eq!(hits[0].title, "Demo A");
        assert!(hits[0].favorite);
        assert_eq!(hits[1].payload, "backup");
        assert!(hits[1].favorite);
        assert_eq!(hits.iter().filter(|h| h.payload == "backup").count(), 1);
        assert!(hits.iter().skip(2).all(|h| !h.favorite && h.kind == HitKind::Action));

        // cùng độ khớp tên → mục ghim được cộng điểm và đứng trước
        p.toggle_favorite_key(&ka);
        p = {
            let mut q = prefs::UserPrefs::default();
            let kb2 = prefs::entry_key(HitKind::App, r"C:\Start\Demo B.lnk");
            q.toggle_favorite_key(&kb2);
            q
        };
        let hits = search_with_prefs("demo", "demo", &apps, None, &p, 1000);
        let apps_hits: Vec<&Hit> = hits.iter().filter(|h| h.kind == HitKind::App).collect();
        assert_eq!(apps_hits[0].title, "Demo B");
        assert!(apps_hits[0].favorite);
        assert!(!apps_hits[1].favorite);
    }

    #[test]
    fn hidden_entries_are_removed_from_search_and_empty_list() {
        let mut p = prefs::UserPrefs::default();
        p.hide_key(&prefs::entry_key(HitKind::App, r"C:\Start\Notepad.lnk"));
        p.hide_key(&prefs::entry_key(HitKind::Action, "cap-region"));
        let apps = vec![app("Notepad", r"C:\Start\Notepad.lnk", "Windows")];

        let hits = search_with_prefs("notepad", "notepad", &apps, None, &p, 1000);
        assert!(!hits.iter().any(|h| h.kind == HitKind::App), "{hits:?}");

        let hits = search_with_prefs("", "", &apps, None, &p, 1000);
        assert!(!hits.iter().any(|h| h.payload == "cap-region"));
        assert_eq!(hits[0].payload, "cap-full", "hành động ẩn bị bỏ, hành động kế tiếp đứng đầu");

        // bỏ ẩn → xuất hiện lại
        p.unhide_key("action:cap-region");
        let hits = search_with_prefs("", "", &apps, None, &p, 1000);
        assert_eq!(hits[0].payload, "cap-region");
    }

    #[test]
    fn frecency_boosts_frequent_recent_entries_deterministically() {
        let apps = vec![
            app("Notepad", r"C:\Start\Notepad.lnk", "Start Menu"),
            app("Notes", r"C:\Start\Notes.lnk", "Start Menu"),
        ];
        let mut p = prefs::UserPrefs::default();
        let now = 1_800_000_000u64;
        for _ in 0..5 {
            p.record_use(HitKind::App, r"C:\Start\Notepad.lnk", now - 60);
        }
        let hits = search_with_prefs("not", "not", &apps, None, &p, now);
        let apps_hits: Vec<&Hit> = hits.iter().filter(|h| h.kind == HitKind::App).collect();
        assert_eq!(apps_hits[0].title, "Notepad", "frecency đủ nâng qua chênh lệch tên nhỏ");
        assert!(apps_hits[0].score > apps_hits[1].score);

        // cùng dữ liệu, mốc now cũ hơn → điểm frecency giảm
        let later = now + 30 * 86_400;
        let hits_later = search_with_prefs("not", "not", &apps, None, &p, later);
        let s_later = hits_later.iter().find(|h| h.title == "Notepad").unwrap().score;
        let s_now = apps_hits[0].score;
        assert!(s_later < s_now, "{s_later} < {s_now}");
    }

    #[test]
    fn bangs_quicklinks_and_engine_choice() {
        let apps = sample_apps();
        let mut p = prefs::UserPrefs::default();
        let now = 1000;

        // bang có sẵn: đúng 1 kết quả Web, tiêu đề nói rõ site, mở URL đúng
        let hits = search_with_prefs("g rust lang", "g rust lang", &apps, None, &p, now);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, HitKind::Web);
        assert!(hits[0].title.contains("Google"), "{}", hits[0].title);
        assert_eq!(hits[0].payload, "https://www.google.com/search?q=rust%20lang");

        let hits = search_with_prefs("yt nhạc việt", "yt nhạc việt", &apps, None, &p, now);
        assert_eq!(hits.len(), 1);
        assert!(hits[0].title.contains("YouTube"));
        assert!(hits[0].payload.starts_with("https://www.youtube.com/results?search_query=nh%E1%BA%A1c"));

        // không kích hoạt khi chỉ có từ khoá hoặc chữ dính liền
        let hits = search_with_prefs("g", "g", &apps, None, &p, now);
        assert!(hits.iter().any(|h| h.kind == HitKind::App || h.kind == HitKind::Action));
        assert!(hits.iter().all(|h| !h.title.starts_with("Tìm trên Google:")), "g trần không phải bang");
        let hits = search_with_prefs("google", "google", &apps, None, &p, now);
        assert!(hits.iter().any(|h| h.kind == HitKind::App && h.title == "Google Chrome"));
        assert!(hits.iter().all(|h| !h.title.starts_with("Tìm trên Google:")));

        // quicklink tự định nghĩa
        p.quicklinks = "fb = https://www.facebook.com/search/top?q=%s\ndòng hỏng\n".into();
        let hits = search_with_prefs("fb chợ tốt", "fb chợ tốt", &apps, None, &p, now);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].payload, "https://www.facebook.com/search/top?q=ch%E1%BB%A3%20t%E1%BB%91t");
        assert_eq!(hits[0].kind, HitKind::Web);

        // công cụ tìm web mặc định: dự phòng + tiền tố ?
        p.engine = SearchEngine::Bing;
        let hits = search_with_prefs("rust gpui", "rust gpui", &apps, None, &p, now);
        let web = hits.last().unwrap();
        assert_eq!(web.kind, HitKind::Web);
        assert!(web.payload.starts_with("https://www.bing.com/search?q=rust%20gpui"), "{}", web.payload);
        assert!(web.subtitle.contains("Bing"));
        let hits = search_with_prefs("?chrome", "?chrome", &apps, None, &p, now);
        assert_eq!(hits[0].kind, HitKind::Web);
        assert_eq!(hits[0].payload, "https://www.bing.com/search?q=chrome");
    }

    #[test]
    fn emoji_colon_trigger_and_normal_queries_unaffected() {
        let apps = sample_apps();
        let hits = search(":smile", &apps);
        assert!(!hits.is_empty());
        assert!(hits.iter().all(|h| h.kind == HitKind::Emoji), "chỉ emoji khi khớp");
        assert_eq!(hits[0].payload, "😀");
        assert!(search(":trai tim", &apps).iter().any(|h| h.kind == HitKind::Emoji && h.payload == "❤️"));
        // thiếu dấu / hoa thường
        assert!(search(":CƯỜI", &apps).iter().any(|h| h.kind == HitKind::Emoji));
        // `:` trần / lạ không phải emoji; không can thiệp giờ, đường dẫn
        assert!(search(":", &apps).iter().all(|h| h.kind != HitKind::Emoji));
        assert!(search(":khongcoemoji", &apps).iter().all(|h| h.kind != HitKind::Emoji));
        let hits = search("10:30", &apps);
        assert!(hits.iter().all(|h| h.kind != HitKind::Emoji));
    }

    #[test]
    fn quick_actions_trigger_only_on_keyword_and_use_raw_argument_or_clipboard() {
        let apps = sample_apps();
        let p = prefs::UserPrefs::default();
        let now = 1000;
        let hits = search_full("upper abc", "upper abc", &apps, None, &p, None, None, None, now);
        let q = hits.iter().find(|h| h.kind == HitKind::Quick).expect("có thao tác nhanh");
        assert_eq!(q.payload, "ABC");
        assert!(q.subtitle.contains("VIẾT HOA"));
        // đối số thô sau khoảng trắng đầu, an toàn Telex
        let hits = search_full("base64 xin chào", "base64 xin chào", &apps, None, &p, None, None, None, now);
        assert_eq!(hits.iter().find(|h| h.kind == HitKind::Quick).unwrap().payload, "eGluIGNow6Bv");
        // sort hiểu \n
        let hits = search_full(r"sort b\na", r"sort b\na", &apps, None, &p, None, None, None, now);
        assert_eq!(hits.iter().find(|h| h.kind == HitKind::Quick).unwrap().payload, "a\nb");
        // không kích hoạt từ dính liền / sai cú pháp → không có Quick
        assert!(search_full("base64x", "base64x", &apps, None, &p, None, None, None, now).iter().all(|h| h.kind != HitKind::Quick));
        assert!(search_full("decode64 !!!", "decode64 !!!", &apps, None, &p, None, None, None, now).iter().all(|h| h.kind != HitKind::Quick));
        assert!(search_full(r"json {bad}", r"json {bad}", &apps, None, &p, None, None, None, now).iter().all(|h| h.kind != HitKind::Quick));
        // từ khoá đứng một mình dùng clipboard truyền vào; không có clipboard / rỗng → không hit
        let hits = search_full("hoa", "hoa", &apps, None, &p, None, None, Some("xin chào"), now);
        let q = hits.iter().find(|h| h.kind == HitKind::Quick).expect("dùng clipboard");
        assert_eq!(q.payload, "XIN CHÀO");
        assert!(search_full("hoa", "hoa", &apps, None, &p, None, None, None, now).iter().all(|h| h.kind != HitKind::Quick));
        assert!(search_full("hoa", "hoa", &apps, None, &p, None, None, Some(""), now).iter().all(|h| h.kind != HitKind::Quick));
        // không chiếm app: gõ "uppercase" vẫn có app nếu tên app khớp, Quick nằm sau nhóm app/hành động
        let apps2 = vec![app("Upper Case", r"C:\Start\Upper Case.lnk", "Upper Case")];
        let hits = search_full("upper", "upper", &apps2, None, &p, None, None, Some("abc"), now);
        let app_idx = hits.iter().position(|h| h.kind == HitKind::App).unwrap();
        let q_idx = hits.iter().position(|h| h.kind == HitKind::Quick).unwrap();
        assert!(app_idx < q_idx, "app khớp mạnh đứng trước thao tác nhanh");
        // từ khoá chỉ khớp mờ với hành động ("hoa" ~ "Khoá máy") → thao tác nhanh phải đứng trước,
        // tránh Enter vô tình chạy Khoá máy; hành động yếu vẫn còn trong danh sách phía sau.
        let hits = search_full("hoa", "hoa", &apps, None, &p, None, None, Some("xin chào"), now);
        let q_idx = hits.iter().position(|h| h.kind == HitKind::Quick).unwrap();
        let lock_idx = hits.iter().position(|h| h.kind == HitKind::Action && h.payload == "lock").unwrap();
        assert!(q_idx < lock_idx, "thao tác nhanh trước hành động khớp mờ: {q_idx} vs {lock_idx}");
        assert_eq!(hits[q_idx].payload, "XIN CHÀO");
    }

    #[test]
    fn snippets_and_commands_search_no_false_trigger_and_clipboard_fallback() {
        let apps = sample_apps();
        let mut p = prefs::UserPrefs::default();
        p.snippets = "sig = Chào {arg} lúc {time}\nmail = {clip}\n".into();
        p.commands = "ping = cmd: echo {arg}\npsdate = ps: Get-Date\n".into();
        let now = 1000;
        let hits = search_full("sig", "sig", &apps, None, &p, None, None, None, now);
        let sn = hits.iter().find(|h| h.kind == HitKind::Snippet).expect("snippet");
        assert!(sn.payload.starts_with("Chào  lúc "), "{}", sn.payload);
        let hits = search_full("sig Lan", "sig Lan", &apps, None, &p, None, None, None, now);
        assert!(hits.iter().find(|h| h.kind == HitKind::Snippet).unwrap().payload.starts_with("Chào Lan lúc "));
        // không kích hoạt từ dính liền
        assert!(search_full("signal", "signal", &apps, None, &p, None, None, None, now).iter().all(|h| h.kind != HitKind::Snippet));
        // snippet dùng {clip} (clipboard truyền vào)
        let hits = search_full("mail", "mail", &apps, None, &p, None, None, Some("Nội dung"), now);
        assert_eq!(hits.iter().find(|h| h.kind == HitKind::Snippet).unwrap().payload, "Nội dung");
        // lệnh: hit kèm payload cmd:/ps: đã mở rộng, đối số được trích dẫn an toàn
        let hits = search_full("ping a & b", "ping a & b", &apps, None, &p, None, None, None, now);
        let cm = hits.iter().find(|h| h.kind == HitKind::Command).expect("lệnh");
        assert!(cm.title.starts_with("Lệnh: "));
        assert_eq!(cm.payload, "cmd:echo \"a & b\"");
        let hits = search_full("psdate", "psdate", &apps, None, &p, None, None, None, now);
        assert_eq!(hits.iter().find(|h| h.kind == HitKind::Command).unwrap().payload, "ps:Get-Date");
        assert!(search_full("pingx", "pingx", &apps, None, &p, None, None, None, now).iter().all(|h| h.kind != HitKind::Command));
        // snippet/lệnh đúng từ khoá đứng trước hành động khớp mờ (vd "mk" ~ "Mở Trang chủ S.ynk")
        let mut p2 = prefs::UserPrefs::default();
        p2.commands = "mk = cmd: echo ok".into();
        let hits = search_full("mk", "mk", &apps, None, &p2, None, None, None, now);
        let cmd_idx = hits.iter().position(|h| h.kind == HitKind::Command).unwrap();
        if let Some(act_idx) = hits.iter().position(|h| h.kind == HitKind::Action) {
            assert!(cmd_idx < act_idx, "lệnh đúng từ khoá trước hành động mờ: {cmd_idx} vs {act_idx}");
        }
        // nhu cầu đọc clipboard
        assert!(query_needs_clipboard("hoa", &p));
        assert!(query_needs_clipboard("mail", &p));
        assert!(!query_needs_clipboard("sig", &p));
        assert!(!query_needs_clipboard("signal", &p));
        assert_eq!(prefs::parse_prefs(&p.to_json()).snippets, p.snippets);
        assert_eq!(prefs::parse_prefs(&p.to_json()).commands, p.commands);
    }

    #[test]
    fn clipboard_and_file_providers_and_forced_prefixes() {
        let apps = sample_apps();
        let p = prefs::UserPrefs::default();
        let now = 10_000;
        let mut store = clip::ClipStore::default();
        store.upsert(clip::entry_from_text("Báo cáo quý 3", now - 600).unwrap());
        let pinned_id = store.entries[0].id.clone();
        store.set_pinned(&pinned_id, true);
        store.upsert(clip::entry_from_files(&[r"C:\a\bao-cao.pdf".into()], now - 120).unwrap());
        store.upsert(clip::entry_from_text("#ff00aa", now - 10).unwrap());
        let files_idx = vec![
            files::FileEntry::new("bao-cao-nam.docx", r"C:\Docs\bao-cao-nam.docx", false, 1),
            files::FileEntry::new("BaoCao", r"C:\Docs\BaoCao", true, 0),
            files::FileEntry::new("khac.txt", r"C:\Docs\khac.txt", false, 0),
        ];
        // thường: có cả mục bộ nhớ tạm và tệp, không lấn nhóm đầu khi app khớp
        let hits = search_full("bao cao", "bao cao", &apps, None, &p, Some(&store), Some(&files_idx), None, now);
        let clips: Vec<&Hit> = hits.iter().filter(|h| h.kind == HitKind::Clip).collect();
        assert_eq!(clips.len(), 2, "văn bản + tệp");
        assert!(clips[0].favorite, "mục ghim đứng trước");
        assert_eq!(clips[0].title, "Báo cáo quý 3");
        assert!(clips[0].subtitle.contains("Đã ghim"));
        let fh: Vec<&Hit> = hits.iter().filter(|h| h.kind == HitKind::File).collect();
        assert_eq!(fh.len(), 2);
        assert_eq!(fh[0].title, "bao-cao-nam.docx", "khớp đầu từ đứng trên khớp chuỗi con");
        assert_eq!(fh[1].title, "BaoCao");
        assert!(fh[1].icon == "folder");
        assert!(fh[0].subtitle.contains(r"C:\Docs"));
        // tiền tố `cb ` ép chỉ bộ nhớ tạm, dùng chuỗi thô
        let hits = search_full("cb bao cao", "cb bao cao", &apps, None, &p, Some(&store), Some(&files_idx), None, now);
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|h| h.kind == HitKind::Clip));
        // `f ` ép chỉ tệp
        let hits = search_full("f bao cao", "f bao cao", &apps, None, &p, Some(&store), Some(&files_idx), None, now);
        assert_eq!(hits.len(), 2);
        assert!(hits.iter().all(|h| h.kind == HitKind::File));
        // `f` trần vẫn tìm thường; `f ` rỗng không kết quả
        assert!(search_full("f", "f", &apps, None, &p, Some(&store), Some(&files_idx), None, now).iter().all(|h| h.kind != HitKind::File));
        assert!(search_full("f ", "f ", &apps, None, &p, Some(&store), Some(&files_idx), None, now).is_empty());
        // màu #RRGGBB → icon clip-color
        let hits = search_full("cb ff00aa", "cb ff00aa", &apps, None, &p, Some(&store), None, None, now);
        assert_eq!(hits[0].icon, "clip-color");
        assert!(hits[0].subtitle.contains("Màu"));
        // \u{1}: mục ghim hiện khi truy vấn trống (cuối danh sách)
        let hits = search_full("", "", &apps, None, &p, Some(&store), None, None, now);
        assert!(hits.iter().any(|h| h.kind == HitKind::Clip && h.favorite && h.payload == pinned_id));
        // ảnh không khớp nội dung chữ, nhưng tìm được theo tên loại; tiêu đề ảnh xem trước
        let png = clip::preview_png_from_rgba(1, 1, &[1, 2, 3, 255]).unwrap();
        store.upsert(clip::entry_from_preview_png(&png, now).unwrap());
        assert!(search_full("cb bao cao", "cb bao cao", &apps, None, &p, Some(&store), None, None, now).iter().all(|h| h.title != "Ảnh xem trước"));
        let hits = search_full("cb anh", "cb anh", &apps, None, &p, Some(&store), None, None, now);
        assert_eq!(hits.len(), 1);
        assert_eq!(hits[0].kind, HitKind::Clip);
        assert_eq!(hits[0].icon, "clip-image");
        assert_eq!(hits[0].title, "Ảnh xem trước");
    }

    #[test]
    fn user_keywords_f_or_cb_override_builtin_prefixes() {
        let apps = sample_apps();
        let now = 10_000;
        let mut store = clip::ClipStore::default();
        store.upsert(clip::entry_from_text("xin chào", now - 5).unwrap());
        let files_idx = vec![files::FileEntry::new("hello.txt", r"C:\Docs\hello.txt", false, 1)];
        // không có keyword người dùng → tiền tố nội bộ `f `/`cb ` vẫn hoạt động
        let p0 = prefs::UserPrefs::default();
        let f0 = search_full("f hello", "f hello", &apps, None, &p0, Some(&store), Some(&files_idx), None, now);
        assert!(f0.iter().any(|h| h.kind == HitKind::File));
        let c0 = search_full("cb xin", "cb xin", &apps, None, &p0, Some(&store), Some(&files_idx), None, now);
        assert!(c0.iter().any(|h| h.kind == HitKind::Clip));
        // quicklink keyword `f` / `cb` thắng tiền tố nội bộ (không trả file/clip)
        let mut p = prefs::UserPrefs::default();
        p.quicklinks = "f = https://example.com/search?q=%s\ncb = https://example.org/?q=%s".into();
        let hits = search_full("f hello", "f hello", &apps, None, &p, Some(&store), Some(&files_idx), None, now);
        assert!(hits.first().is_some_and(|h| h.kind == HitKind::Web && h.payload.starts_with("https://example.com/")), "{hits:?}");
        assert!(hits.iter().all(|h| h.kind != HitKind::File));
        let hits = search_full("cb xin", "cb xin", &apps, None, &p, Some(&store), Some(&files_idx), None, now);
        assert!(hits.first().is_some_and(|h| h.kind == HitKind::Web && h.payload.starts_with("https://example.org/")), "{hits:?}");
        assert!(hits.iter().all(|h| h.kind != HitKind::Clip));
        // snippet keyword `f` thắng tiền tố `f `
        let mut p = prefs::UserPrefs::default();
        p.snippets = "f = Trả lời {arg}".into();
        let hits = search_full("f nhé", "f nhé", &apps, None, &p, Some(&store), Some(&files_idx), None, now);
        assert!(hits.iter().any(|h| h.kind == HitKind::Snippet && h.payload == "Trả lời nhé"), "{hits:?}");
        assert!(hits.iter().all(|h| h.kind != HitKind::File));
        // lệnh keyword `cb` thắng tiền tố `cb `
        let mut p = prefs::UserPrefs::default();
        p.commands = "cb = cmd: echo {arg}".into();
        let hits = search_full("cb hi", "cb hi", &apps, None, &p, Some(&store), Some(&files_idx), None, now);
        assert!(hits.iter().any(|h| h.kind == HitKind::Command && h.payload == "cmd:echo \"hi\""), "{hits:?}");
        assert!(hits.iter().all(|h| h.kind != HitKind::Clip));
    }

    #[test]
    fn system_and_snap_actions_are_findable_and_destructive_flagged() {
        let apps = sample_apps();
        let find_action = |q: &str| -> Vec<&ActionDef> {
            let hits = search(q, &apps);
            hits.iter().filter(|h| h.kind == HitKind::Action).map(|h| ACTIONS.iter().find(|a| a.id == h.payload).unwrap()).collect()
        };
        // hành động cũ giữ nguyên
        assert_eq!(find_action("chup").iter().filter(|a| a.id == "cap-region").count(), 1);
        assert!(find_action("backup").iter().any(|a| a.id == "backup"));
        // hành động hệ thống mới, tìm bằng cả tiếng Việt không dấu và tiếng Anh
        for (q, id) in [
            ("khoa may", "lock"),
            ("lock", "lock"),
            ("ngu may", "sleep"),
            ("sleep", "sleep"),
            ("dang xuat", "logoff"),
            ("logoff", "logoff"),
            ("khoi dong lai", "restart"),
            ("restart", "restart"),
            ("tat may", "shutdown"),
            ("shutdown", "shutdown"),
            ("don thung rac", "recycle"),
            ("mute", "mute"),
            ("tat man hinh", "screen-off"),
        ] {
            let found = find_action(q);
            assert!(found.iter().any(|a| a.id == id), "gõ {q:?} phải thấy {id}: {found:?}");
        }
        // xếp cửa sổ
        assert!(find_action("nua trai").iter().any(|a| a.id == "snap-left"));
        assert!(find_action("snap right").iter().any(|a| a.id == "snap-right"));
        assert!(find_action("goc tren phai").iter().any(|a| a.id == "snap-tr"));
        assert!(find_action("1/3 giua").iter().any(|a| a.id == "snap-third-center"));
        assert!(find_action("chinh giua").iter().any(|a| a.id == "snap-center"));
        // phân loại phá huỷ khớp cờ trong ACTIONS + bảng confirm
        let mut ids = HashSet::new();
        for a in ACTIONS {
            assert!(ids.insert(a.id), "id hành động trùng: {}", a.id);
            assert_eq!(a.destructive, confirm::needs_action_confirm(a.id), "{}", a.id);
        }
        assert_eq!(ACTIONS.iter().filter(|a| a.destructive).count(), 4, "logoff/restart/shutdown/recycle");
        assert!(sysact::supports("lock") && sysact::supports("screen-off"));
        assert!(!sysact::supports("snap-left"));
        assert!(layout::SnapZone::ALL.iter().all(|z| ACTIONS.iter().any(|a| a.id == z.id())));
    }

    #[test]
    fn cached_apps_expire_and_drop_documents_and_web_links() {
        let raw = format!(
            r#"{{"saved_at":100,"apps":[{{"name":"Claude","path":"shell:AppsFolder\\Claude_x!Claude","hint":"Microsoft Store"}},{{"name":"Inno Setup Documentation","path":"shell:AppsFolder\\C:\\App\\ISetup.chm","hint":"Windows"}},{{"name":"Inno Setup FAQ","path":"shell:AppsFolder\\C:\\App\\isfaq.url","hint":"Windows"}},{{"name":"Web","path":"shell:AppsFolder\\https://example.com","hint":"Windows"}}]}}"#
        );
        let fresh = parse_cached_apps(Some(&raw), 100 + APPS_CACHE_TTL).unwrap();
        assert_eq!(fresh.len(), 1);
        assert_eq!(fresh[0].name, "Claude");
        assert!(parse_cached_apps(Some(&raw), 101 + APPS_CACHE_TTL).is_none(), "quá hạn thì bỏ cache");
        assert!(parse_cached_apps(Some("không phải json"), 100).is_none());
    }
}
