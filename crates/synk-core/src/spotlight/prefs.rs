//! Tuỳ chọn người dùng cho Spotlight (`%LOCALAPPDATA%\S.ynk\spot-user.json`):
//! bí danh, yêu thích (ghim), mục đã ẩn, xếp hạng học theo tần suất + độ mới (frecency),
//! công cụ tìm web mặc định và quicklink tự định nghĩa.
//!
//! Định danh mục ổn định qua các lần quét lại: `loại:payload viết thường`
//! (vd `app:c:\start\chrome.lnk`, `action:cap-region`). File có `version`, parse chịu lỗi
//! (file hỏng / thiếu trường / phiên bản cũ không làm sập tìm kiếm), ghi nguyên tử qua file tạm.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::SystemTime;

use super::bangs::SearchEngine;
use super::matcher;
use super::{AppEntry, HitKind, ACTIONS};
use crate::settings;

pub const PREFS_VERSION: u32 = 1;
/// Bảng frecency có giới hạn để file không phình vô hạn.
pub const MAX_FRECENCY: usize = 200;
/// Điểm thưởng khi trùng khớp bí danh.
pub const ALIAS_EXACT_SCORE: i32 = 6000;
pub const ALIAS_PREFIX_BASE: i32 = 3000;
/// Mục yêu thích khớp truy vấn được cộng điểm để giữ thứ hạng đầu nhóm.
pub const FAVORITE_BOOST: i32 = 180;
/// Hệ số nhân của điểm frecency (giá trị tối đa ~ vài chục điểm).
pub const FRECENCY_WEIGHT: f64 = 40.0;
/// Chu kỳ bán rã của độ mới: 14 ngày.
pub const FRECENCY_HALF_LIFE_DAYS: f64 = 14.0;

pub fn now_secs() -> u64 {
    SystemTime::now().duration_since(SystemTime::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

fn kind_slug(kind: HitKind) -> &'static str {
    match kind {
        HitKind::Calc => "calc",
        HitKind::Action => "action",
        HitKind::App => "app",
        HitKind::Url => "url",
        HitKind::Path => "path",
        HitKind::Web => "web",
        HitKind::Clip => "clip",
        HitKind::Quick => "quick",
        HitKind::Snippet => "snippet",
        HitKind::Command => "command",
        HitKind::File => "file",
        HitKind::Emoji => "emoji",
    }
}

/// Khoá ổn định cho một mục kết quả: `loại:payload` (payload cắt khoảng trắng, viết thường).
pub fn entry_key(kind: HitKind, payload: &str) -> String {
    format!("{}:{}", kind_slug(kind), payload.trim().to_lowercase())
}

/// Tách khoá thành `(loại, payload)`.
pub fn split_key(key: &str) -> Option<(&str, &str)> {
    let (k, p) = key.split_once(':')?;
    if k.is_empty() || p.is_empty() {
        return None;
    }
    Some((k, p))
}

/// Chuẩn hoá chuỗi để so bí danh: bỏ dấu tiếng Việt, chữ thường, gộp khoảng trắng.
fn norm_alias(s: &str) -> String {
    let folded: String = matcher::fold(s.trim()).into_iter().collect();
    folded.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Bí danh chỉ khớp khi gõ đúng cả bí danh hoặc phần đầu của bí danh — KHÔNG khớp dãy con rời rạc.
pub fn alias_match_score(query: &str, alias: &str) -> Option<i32> {
    let q = norm_alias(query);
    let a = norm_alias(alias);
    if q.is_empty() || a.is_empty() {
        return None;
    }
    if a == q {
        return Some(ALIAS_EXACT_SCORE);
    }
    if a.starts_with(&q) {
        let extra = (a.chars().count().saturating_sub(q.chars().count())) as i32;
        return Some(ALIAS_PREFIX_BASE - extra.min(400));
    }
    None
}

/// Điểm frecency: tần suất (log) nhân độ suy giảm theo thời gian kể từ lần mở cuối.
pub fn frecency_boost(last: u64, count: u32, now: u64) -> i32 {
    if count == 0 {
        return 0;
    }
    let age_days = now.saturating_sub(last) as f64 / 86_400.0;
    let decay = 0.5f64.powf(age_days / FRECENCY_HALF_LIFE_DAYS);
    let freq = (count.min(20) as f64).ln_1p();
    (freq * decay * FRECENCY_WEIGHT).round() as i32
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FrecEntry {
    /// thời điểm mở gần nhất (giây Unix)
    pub last: u64,
    pub count: u32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct UserPrefs {
    pub version: u32,
    /// khoá mục → bí danh
    pub aliases: BTreeMap<String, String>,
    /// các khoá yêu thích theo thứ tự ghim (Ctrl+1…9, Ctrl+0)
    pub favorites: Vec<String>,
    /// các khoá bị ẩn khỏi tìm kiếm
    pub hidden: Vec<String>,
    pub frecency: BTreeMap<String, FrecEntry>,
    pub engine: SearchEngine,
    /// văn bản quicklink thô (mỗi dòng `từkhoá = https://…%s`)
    pub quicklinks: String,
    /// bật lịch sử bộ nhớ tạm của Spotlight (mặc định TẮT)
    pub clip_enabled: bool,
    /// cửa sổ Spotlight gọn (680×360, dòng thấp hơn, ẩn hàng widget)
    pub compact: bool,
    /// tìm tệp theo tên trong các thư mục người dùng (mặc định BẬT, chỉ 6 thư mục cá nhân)
    pub files_enabled: bool,
    /// danh sách thư mục gốc thô (phân tách `;` / xuống dòng; trống = 6 thư mục mặc định)
    pub file_roots: String,
    /// văn bản đoạn ghi nhanh thô (mỗi dòng `từkhoá = văn bản`)
    pub snippets: String,
    /// văn bản lệnh tùy chỉnh thô (mỗi dòng `từkhoá = [cmd:|ps:]lệnh`)
    pub commands: String,
}

impl Default for UserPrefs {
    fn default() -> Self {
        Self {
            version: PREFS_VERSION,
            aliases: BTreeMap::new(),
            favorites: Vec::new(),
            hidden: Vec::new(),
            frecency: BTreeMap::new(),
            engine: SearchEngine::Google,
            quicklinks: String::new(),
            clip_enabled: false,
            compact: false,
            files_enabled: true,
            file_roots: String::new(),
            snippets: String::new(),
            commands: String::new(),
        }
    }
}

impl UserPrefs {
    pub fn alias_for_key(&self, key: &str) -> Option<&str> {
        self.aliases.get(key).map(String::as_str)
    }

    pub fn set_alias_key(&mut self, key: &str, alias: &str) {
        let a: String = alias.trim().chars().filter(|c| !c.is_control()).collect();
        if a.is_empty() {
            self.aliases.remove(key);
        } else {
            self.aliases.insert(key.to_string(), a);
        }
    }

    pub fn clear_alias_key(&mut self, key: &str) {
        self.aliases.remove(key);
    }

    pub fn is_favorite_key(&self, key: &str) -> bool {
        self.favorites.iter().any(|k| k == key)
    }

    /// Ghim / bỏ ghim; trả trạng thái mới.
    pub fn toggle_favorite_key(&mut self, key: &str) -> bool {
        if let Some(i) = self.favorites.iter().position(|k| k == key) {
            self.favorites.remove(i);
            false
        } else {
            self.favorites.push(key.to_string());
            true
        }
    }

    pub fn unpin_key(&mut self, key: &str) {
        self.favorites.retain(|k| k != key);
    }

    pub fn is_hidden_key(&self, key: &str) -> bool {
        self.hidden.iter().any(|k| k == key)
    }

    pub fn hide_key(&mut self, key: &str) {
        if !self.is_hidden_key(key) {
            self.hidden.push(key.to_string());
        }
    }

    pub fn unhide_key(&mut self, key: &str) {
        self.hidden.retain(|k| k != key);
    }

    /// Ghi nhận lần mở / chạy một mục (bỏ qua web dự phòng, URL mở trực tiếp, máy tính, tệp).
    /// Tệp không xếp hạng bằng frecency (không trừ slot bảng của app/hành động). Trả `true` nếu đổi.
    pub fn record_use(&mut self, kind: HitKind, payload: &str, now: u64) -> bool {
        if !matches!(kind, HitKind::App | HitKind::Action | HitKind::Path) {
            return false;
        }
        let key = entry_key(kind, payload);
        let e = self.frecency.entry(key).or_insert(FrecEntry { last: 0, count: 0 });
        e.last = now;
        e.count = e.count.saturating_add(1).min(9999);
        self.bound_frecency();
        true
    }

    fn bound_frecency(&mut self) {
        while self.frecency.len() > MAX_FRECENCY {
            let oldest = self
                .frecency
                .iter()
                .min_by(|a, b| a.1.last.cmp(&b.1.last).then_with(|| a.0.cmp(b.0)))
                .map(|(k, _)| k.clone());
            match oldest {
                Some(k) => {
                    self.frecency.remove(&k);
                }
                None => break,
            }
        }
    }

    pub fn frecency_boost_key(&self, key: &str, now: u64) -> i32 {
        self.frecency.get(key).map(|e| frecency_boost(e.last, e.count, now)).unwrap_or(0)
    }

    /// Dọn mục ẩn trỏ tới app / hành động không còn tồn tại. Trả `true` nếu có thay đổi.
    /// Chỉ dọn mục app khi `apps_complete` = danh sách app đã đầy đủ (cache AppsFolder còn hạn
    /// hoặc quét nền xong); snapshot nhanh lúc mới mở có thể thiếu app Store nên phải giữ nguyên.
    pub fn prune_hidden(&mut self, apps: &[AppEntry], apps_complete: bool) -> bool {
        let before = self.hidden.len();
        self.hidden.retain(|key| match split_key(key) {
            Some(("action", id)) => ACTIONS.iter().any(|a| entry_key(HitKind::Action, a.id) == *key || a.id.eq_ignore_ascii_case(id)),
            Some(("app", _)) if apps_complete => apps.iter().any(|a| entry_key(HitKind::App, &a.path) == *key),
            _ => true,
        });
        self.hidden.len() != before
    }

    /// JSON gọn, ổn định thứ tự.
    pub fn to_json(&self) -> String {
        let aliases: serde_json::Map<String, serde_json::Value> =
            self.aliases.iter().map(|(k, v)| (k.clone(), serde_json::Value::String(v.clone()))).collect();
        let frec: serde_json::Map<String, serde_json::Value> = self
            .frecency
            .iter()
            .map(|(k, e)| (k.clone(), serde_json::json!({"last": e.last, "count": e.count})))
            .collect();
        let v = serde_json::json!({
            "version": PREFS_VERSION,
            "aliases": aliases,
            "favorites": self.favorites,
            "hidden": self.hidden,
            "frecency": frec,
            "engine": self.engine.id(),
            "quicklinks": self.quicklinks,
            "clip_enabled": self.clip_enabled,
            "compact": self.compact,
            "files_enabled": self.files_enabled,
            "file_roots": self.file_roots,
            "snippets": self.snippets,
            "commands": self.commands,
        });
        v.to_string()
    }
}

fn parse_string_list(v: Option<&serde_json::Value>) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(arr) = v.and_then(|x| x.as_array()) {
        for it in arr {
            if let Some(s) = it.as_str() {
                let s = s.trim();
                if !s.is_empty() && !out.iter().any(|x: &String| x == s) {
                    out.push(s.to_string());
                }
            }
        }
    } else if let Some(s) = v.and_then(|x| x.as_str()) {
        // chịu lỗi: chuỗi đơn phân tách bằng dòng
        for line in s.lines() {
            let line = line.trim();
            if !line.is_empty() && !out.iter().any(|x: &String| x == line) {
                out.push(line.to_string());
            }
        }
    }
    out
}

/// Parse chịu lỗi: đọc từng trường riêng; trường sai kiểu bị bỏ thay vì mất cả file.
/// JSON hỏng hoàn toàn → mặc định (tìm kiếm vẫn chạy bình thường).
pub fn parse_prefs(raw: &str) -> UserPrefs {
    let mut out = UserPrefs::default();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(raw.trim_start_matches('\u{feff}')) else { return out };
    let Some(obj) = v.as_object() else { return out };
    out.version = obj.get("version").and_then(|x| x.as_u64()).unwrap_or(PREFS_VERSION as u64) as u32;
    if let Some(a) = obj.get("aliases").and_then(|x| x.as_object()) {
        for (k, val) in a {
            let k = k.trim();
            if k.is_empty() {
                continue;
            }
            if let Some(s) = val.as_str() {
                let s: String = s.trim().chars().filter(|c| !c.is_control()).collect();
                if !s.is_empty() {
                    out.aliases.insert(k.to_string(), s);
                }
            }
        }
    }
    out.favorites = parse_string_list(obj.get("favorites"));
    out.hidden = parse_string_list(obj.get("hidden"));
    if let Some(f) = obj.get("frecency").and_then(|x| x.as_object()) {
        for (k, val) in f {
            let k = k.trim();
            if k.is_empty() {
                continue;
            }
            let (Some(last), Some(count)) = (
                val.get("last").and_then(|x| x.as_u64()),
                val.get("count").and_then(|x| x.as_u64()),
            ) else {
                continue;
            };
            if count == 0 {
                continue;
            }
            out.frecency.insert(k.to_string(), FrecEntry { last, count: count.min(9999) as u32 });
        }
        out.bound_frecency();
    }
    if let Some(e) = obj.get("engine").and_then(|x| x.as_str()) {
        if let Some(eng) = SearchEngine::from_id(e) {
            out.engine = eng;
        }
    }
    match obj.get("quicklinks") {
        Some(serde_json::Value::String(s)) => out.quicklinks = s.clone(),
        Some(serde_json::Value::Array(arr)) => {
            out.quicklinks = arr.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("\n");
        }
        _ => {}
    }
    out.clip_enabled = obj.get("clip_enabled").and_then(|x| x.as_bool()).unwrap_or(false);
    out.compact = obj.get("compact").and_then(|x| x.as_bool()).unwrap_or(false);
    out.files_enabled = obj.get("files_enabled").and_then(|x| x.as_bool()).unwrap_or(true);
    for (key, slot) in [("file_roots", &mut out.file_roots), ("snippets", &mut out.snippets), ("commands", &mut out.commands)] {
        match obj.get(key) {
            Some(serde_json::Value::String(s)) => *slot = s.clone(),
            Some(serde_json::Value::Array(arr)) => {
                *slot = arr.iter().filter_map(|x| x.as_str()).collect::<Vec<_>>().join("\n");
            }
            _ => {}
        }
    }
    out
}

pub fn prefs_file() -> PathBuf {
    settings::settings_file().with_file_name("spot-user.json")
}

static ATOMIC_TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);

/// Ghi nguyên tử: ghi file tạm duy nhất (pid + bộ đếm) cùng thư mục rồi đổi tên đè lên đích.
/// Tên tạm duy nhất để thread/tiến trình ghi đồng thời không giẫm lên file tạm của nhau.
pub fn write_atomic(path: &Path, data: &str) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            let _ = std::fs::create_dir_all(parent);
        }
    }
    let name = path.file_name().and_then(|s| s.to_str()).unwrap_or("spot-user");
    let seq = ATOMIC_TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let tmp = path.with_file_name(format!("{name}.{}.{seq}.tmp", std::process::id()));
    let res = (|| -> std::io::Result<()> {
        std::fs::write(&tmp, data.as_bytes())?;
        std::fs::rename(&tmp, path)
    })();
    if res.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    res
}

static CACHE: LazyLock<Mutex<Option<(Option<SystemTime>, u64, UserPrefs)>>> = LazyLock::new(|| Mutex::new(None));

fn file_meta(path: &Path) -> (Option<SystemTime>, u64) {
    match std::fs::metadata(path) {
        Ok(m) => (m.modified().ok(), m.len()),
        Err(_) => (None, 0),
    }
}

/// Nạp từ đĩa, cache theo (mtime, kích thước) để vẽ lại không đọc file liên tục.
pub fn load_prefs() -> UserPrefs {
    let path = prefs_file();
    let meta = file_meta(&path);
    if let Some((m, len, p)) = CACHE.lock().unwrap_or_else(|e| e.into_inner()).as_ref() {
        if *m == meta.0 && *len == meta.1 {
            return p.clone();
        }
    }
    let raw = std::fs::read_to_string(&path).unwrap_or_default();
    let p = if raw.is_empty() { UserPrefs::default() } else { parse_prefs(&raw) };
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = Some((meta.0, meta.1, p.clone()));
    p
}

/// Ghi ra `spot-user.json` (nguyên tử) và xoá cache đọc.
pub fn save_prefs(p: &UserPrefs) {
    let s = p.to_json();
    if let Err(e) = write_atomic(&prefs_file(), &s) {
        settings::perf("spot.log", &format!("luu spot-user.json loi: {e}"));
    }
    *CACHE.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn p3(path: &str) -> AppEntry {
        AppEntry { name: "App".into(), path: path.into(), hint: "Test".into() }
    }

    #[test]
    fn entry_keys_are_stable_and_case_insensitive() {
        let a = entry_key(HitKind::App, r"C:\Start\Google Chrome.lnk");
        let b = entry_key(HitKind::App, r"  c:\start\google chrome.lnk ");
        assert_eq!(a, b);
        assert_eq!(a, "app:c:\\start\\google chrome.lnk");
        assert_eq!(entry_key(HitKind::Action, "cap-region"), "action:cap-region");
        assert_ne!(entry_key(HitKind::App, "x"), entry_key(HitKind::Action, "x"));
        assert_eq!(split_key(&a), Some(("app", r"c:\start\google chrome.lnk")));
        assert!(split_key("khongco").is_none());
    }

    #[test]
    fn alias_match_exact_prefix_only_no_subsequence() {
        assert_eq!(alias_match_score("calc", "calc"), Some(ALIAS_EXACT_SCORE));
        assert_eq!(alias_match_score("  CALC ", "Calc"), Some(ALIAS_EXACT_SCORE));
        assert!(alias_match_score("ca", "calc").unwrap() >= ALIAS_PREFIX_BASE - 400);
        assert!(alias_match_score("ca", "calc").unwrap() < ALIAS_EXACT_SCORE);
        // không khớp dãy con rời rạc
        assert!(alias_match_score("cl", "calc").is_none());
        assert!(alias_match_score("c", "calc").is_some(), "phần đầu vẫn khớp");
        assert!(alias_match_score("al", "calc").is_none());
        assert!(alias_match_score("calcx", "calc").is_none());
        assert!(alias_match_score("", "calc").is_none());
        assert!(alias_match_score("c", "").is_none());
        // bí danh ngắn hơn truy vấn cũng không khớp
        assert!(alias_match_score("calculator", "calc").is_none());
        // bỏ dấu
        assert_eq!(alias_match_score("chup", "Chụp"), Some(ALIAS_EXACT_SCORE));
    }

    #[test]
    fn frecency_rewards_count_and_recency() {
        let now = 1_800_000_000u64;
        let recent = frecency_boost(now - 3600, 3, now);
        let older = frecency_boost(now - 30 * 86_400, 3, now);
        let more = frecency_boost(now - 3600, 12, now);
        assert!(recent > older, "{recent} > {older}");
        assert!(more > recent, "{more} > {recent}");
        assert!(recent > 0);
        assert_eq!(frecency_boost(now, 0, now), 0);
        let ancient = frecency_boost(now - 365 * 86_400, 5, now);
        assert_eq!(ancient, 0, "quá cũ thì gần như hết ảnh hưởng");
        // now trước last (lệch đồng hồ) không tràn số
        assert!(frecency_boost(now + 999, 3, now) > 0);
    }

    #[test]
    fn record_use_ignores_web_url_calc_and_bounds_table() {
        let mut p = UserPrefs::default();
        assert!(!p.record_use(HitKind::Web, "https://x", 1));
        assert!(!p.record_use(HitKind::Url, "https://x", 1));
        assert!(!p.record_use(HitKind::Calc, "4", 1));
        assert!(!p.record_use(HitKind::File, r"C:\Docs\a.txt", 1), "tệp không ghi frecency");
        assert!(p.frecency.is_empty());

        assert!(p.record_use(HitKind::App, r"C:\A.lnk", 100));
        assert!(p.record_use(HitKind::App, r"C:\A.lnk", 200));
        let e = &p.frecency["app:c:\\a.lnk"];
        assert_eq!((e.last, e.count), (200, 2));
        assert!(p.frecency_boost_key("app:c:\\a.lnk", 200) > 0);

        for i in 0..(MAX_FRECENCY + 30) {
            p.record_use(HitKind::Action, &format!("act-{i}"), 1000 + i as u64);
        }
        assert_eq!(p.frecency.len(), MAX_FRECENCY);
        assert!(p.frecency.contains_key(&format!("action:act-{}", MAX_FRECENCY + 29)), "giữ mục mới nhất");
        assert!(!p.frecency.contains_key("app:c:\\a.lnk"), "mục cũ nhất bị loại");
    }

    #[test]
    fn favorites_aliases_hidden_roundtrip_and_lenient_parse() {
        let mut p = UserPrefs::default();
        p.set_alias_key("action:cap-region", "  chup  ");
        p.set_alias_key("app:x", "");
        assert_eq!(p.alias_for_key("action:cap-region"), Some("chup"));
        assert!(p.alias_for_key("app:x").is_none());
        assert!(p.toggle_favorite_key("app:c:\\a.lnk"));
        assert!(p.toggle_favorite_key("action:cap-region"));
        assert!(!p.toggle_favorite_key("app:c:\\a.lnk"));
        assert_eq!(p.favorites, vec!["action:cap-region"]);
        p.hide_key("app:c:\\b.lnk");
        p.record_use(HitKind::App, r"C:\A.lnk", 500);
        p.engine = SearchEngine::CocCoc;
        p.quicklinks = "fb = https://www.facebook.com/search/top?q=%s".into();

        let json = p.to_json();
        let back = parse_prefs(&json);
        assert_eq!(back, p);

        // JSON hỏng → mặc định, không panic
        assert_eq!(parse_prefs("không phải json"), UserPrefs::default());
        assert_eq!(parse_prefs("[]"), UserPrefs::default());
        // trường sai kiểu bị bỏ riêng lẻ, các trường đúng vẫn giữ
        let partial = r#"{"version":99,"aliases":{"action:x":5,"action:y":"hai"},"favorites":"app:a\napp:b\napp:a","hidden":[1,"app:c"],"frecency":{"app:a":{"last":10,"count":2},"app:b":{"last":"x"},"app:c":{"last":1,"count":0}},"engine":"unknown","quicklinks":["k = https://x/%s"]}"#;
        let q = parse_prefs(partial);
        assert_eq!(q.version, 99);
        assert_eq!(q.aliases.len(), 1);
        assert_eq!(q.alias_for_key("action:y"), Some("hai"));
        assert_eq!(q.favorites, vec!["app:a", "app:b"]);
        assert_eq!(q.hidden, vec!["app:c"]);
        assert_eq!(q.frecency.len(), 1);
        assert_eq!(q.frecency["app:a"], FrecEntry { last: 10, count: 2 });
        assert_eq!(q.engine, SearchEngine::Google, "engine lạ → mặc định");
        assert_eq!(q.quicklinks, "k = https://x/%s");
    }

    #[test]
    fn prune_hidden_drops_stale_apps_and_unknown_actions() {
        let mut p = UserPrefs::default();
        p.hide_key(&entry_key(HitKind::App, r"C:\Con.lnk"));
        p.hide_key(&entry_key(HitKind::App, r"C:\Mat.lnk"));
        p.hide_key("action:cap-region");
        p.hide_key("action:khong-ton-tai");
        p.hide_key("path:c:\\tmp");
        let apps = vec![p3(r"C:\Con.lnk")];
        // Danh sách mới chỉ là snapshot nhanh (chưa đủ nguồn AppsFolder) → chưa được xoá mục app;
        // hành động là danh sách tĩnh nên vẫn dọn được mục không tồn tại.
        assert!(p.prune_hidden(&apps, false));
        assert!(p.is_hidden_key(&entry_key(HitKind::App, r"C:\Con.lnk")));
        assert!(p.is_hidden_key(&entry_key(HitKind::App, r"C:\Mat.lnk")), "app vắng mặt vì snapshot dở vẫn giữ");
        assert!(p.is_hidden_key("action:cap-region"));
        assert!(!p.is_hidden_key("action:khong-ton-tai"), "hành động là danh sách tĩnh, dọn được");
        assert!(p.is_hidden_key("path:c:\\tmp"), "loại khác giữ nguyên");
        assert!(!p.prune_hidden(&apps, false), "lần sau không còn gì để dọn");

        // Đủ nguồn app (cache còn hạn / quét nền hoàn tất) → mới dọn app không còn tồn tại.
        let mut p2 = UserPrefs::default();
        p2.hide_key(&entry_key(HitKind::App, r"C:\Con.lnk"));
        p2.hide_key(&entry_key(HitKind::App, r"C:\Mat.lnk"));
        p2.hide_key("action:khong-ton-tai");
        p2.hide_key("path:c:\\tmp");
        assert!(p2.prune_hidden(&apps, true));
        assert!(p2.is_hidden_key(&entry_key(HitKind::App, r"C:\Con.lnk")));
        assert!(!p2.is_hidden_key(&entry_key(HitKind::App, r"C:\Mat.lnk")));
        assert!(!p2.is_hidden_key("action:khong-ton-tai"));
        assert!(p2.is_hidden_key("path:c:\\tmp"));
        assert!(!p2.prune_hidden(&apps, true));
        // Cờ complete nhưng danh sách rỗng: mục app là app đã gỡ → dọn sạch.
        let mut full = UserPrefs::default();
        full.hide_key("app:c:\\stale.lnk");
        assert!(full.prune_hidden(&[], true));
        assert!(!full.is_hidden_key("app:c:\\stale.lnk"));

        // Snapshot chưa đầy đủ (kể cả rỗng) không xoá mục ẩn của app.
        let mut q = UserPrefs::default();
        q.hide_key("app:shell:appsfolder\\store!app");
        assert!(!q.prune_hidden(&[], false));
        assert!(q.is_hidden_key("app:shell:appsfolder\\store!app"));
    }

    #[test]
    fn atomic_write_roundtrip() {
        let dir = std::env::temp_dir().join(format!("synk-spot-prefs-test-{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let path = dir.join("spot-user.json");
        let mut p = UserPrefs::default();
        p.set_alias_key("action:cap-region", "chup");
        p.favorites.push("action:cap-region".into());
        let s = p.to_json();
        write_atomic(&path, &s).unwrap();
        let got = std::fs::read_to_string(&path).unwrap();
        assert_eq!(parse_prefs(&got), p);
        assert!(!dir.join("spot-user.json.tmp").exists(), "file tạm được dời sang đích");
        // ghi lần hai đè lên file cũ được (Windows rename replace)
        p.hidden.push("action:backup".into());
        write_atomic(&path, &p.to_json()).unwrap();
        assert_eq!(parse_prefs(&std::fs::read_to_string(&path).unwrap()), p);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
