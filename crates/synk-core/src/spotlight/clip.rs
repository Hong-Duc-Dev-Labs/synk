//! Lịch sử bộ nhớ tạm của Spotlight (mặc định TẮT):
//! - Kho có giới hạn (`đọc/ghi` JSON nguyên tử `%LOCALAPPDATA%\S.ynk\spot-clip.json`) 50 mục chưa ghim
//!   + 30 mục đã ghim, tổng văn bản ≤ 4 MB; trùng nội dung thì đưa lên đầu; ghim không bị cắt khi dọn.
//! - Hỗ trợ Văn bản (≤ 200 KB), Danh sách tệp (`CF_HDROP`, ≤ 20 đường dẫn), Ảnh (xem trước PNG ≤ 256 px
//!   lưu ở `%LOCALAPPDATA%\S.ynk\spot-clip\<hash>.png`, tối đa 30 tệp / 8 MB, dọn tệp mồ côi).
//! - Bỏ qua mục bị Windows đánh dấu bí mật (`ExcludeClipboardContentFromMonitorProcessing`,
//!   `Clipboard Viewer Ignore`, `CanIncludeInClipboardHistory == 0`). Không bao giờ ghi log nội dung.
//! - Theo dõi bằng luồng nền nhỏ (hỏi `GetClipboardSequenceNumber` mỗi ~250 ms) — không chặn giao diện,
//!   dừng sạch khi tắt. Bỏ qua đúng một lần bản ghi do chính S.ynk đặt lại để tránh vòng lặp.
//! - Ảnh lưu dạng ảnh xem trước thu nhỏ (≤ 256 px); dán lại ảnh sẽ đặt đúng ảnh xem trước đó.

use std::collections::HashSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex, MutexGuard};
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::hash;
use super::matcher;
use super::prefs;

pub const CLIP_VERSION: u32 = 1;
pub const MAX_UNPINNED: usize = 50;
pub const MAX_PINNED: usize = 30;
pub const MAX_TEXT_BYTES: usize = 200 * 1024;
pub const MAX_STORE_TEXT_BYTES: usize = 4 * 1024 * 1024;
pub const MAX_FILES: usize = 20;
pub const MAX_PREVIEW_DIM: u32 = 256;
pub const MAX_PREVIEW_FILES: usize = 30;
pub const MAX_PREVIEW_BYTES: u64 = 8 * 1024 * 1024;
const MAX_IMAGE_SRC_PIXELS: u64 = 40_000_000;
const MAX_CLIPBOARD_BLOB: usize = 80 * 1024 * 1024;
const POLL_MS: u64 = 250;

pub const EXCLUDE_MONITOR_FORMAT: &str = "ExcludeClipboardContentFromMonitorProcessing";
pub const VIEWER_IGNORE_FORMAT: &str = "Clipboard Viewer Ignore";
pub const CAN_INCLUDE_FORMAT: &str = "CanIncludeInClipboardHistory";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ClipKind {
    Text,
    Files,
    Image,
}

impl ClipKind {
    pub fn id(self) -> &'static str {
        match self {
            Self::Text => "text",
            Self::Files => "files",
            Self::Image => "image",
        }
    }

    fn from_id(s: &str) -> Option<Self> {
        match s {
            "text" => Some(Self::Text),
            "files" => Some(Self::Files),
            "image" => Some(Self::Image),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ClipEntry {
    /// băm nội dung (16 ký tự hex) — cũng là khoá khử trùng
    pub id: String,
    pub kind: ClipKind,
    /// văn bản (rỗng với tệp/ảnh)
    pub text: String,
    /// danh sách đường dẫn (kind = Files)
    pub files: Vec<String>,
    /// tên tệp PNG xem trước trong thư mục `spot-clip` (kind = Image)
    pub image: String,
    pub pinned: bool,
    /// giây Unix lúc sao chép
    pub time: u64,
}

// ---------------------------------------------------------------- định dạng loại trừ (thuần + test)

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExcludeInfo {
    pub exclude_monitor: bool,
    pub viewer_ignore: bool,
    pub can_include_history: Option<u32>,
}

/// Quy tắc loại trừ: có format ẩn khỏi giám sát / Clipboard Viewer Ignore, hoặc
/// `CanIncludeInClipboardHistory` = DWORD 0 → không lưu.
pub fn is_excluded(info: &ExcludeInfo) -> bool {
    info.exclude_monitor || info.viewer_ignore || info.can_include_history == Some(0)
}

/// Dựng `ExcludeInfo` từ danh sách tên format đang có + giá trị DWORD `CanIncludeInClipboardHistory`
/// (nếu có). Thuần để test không cần clipboard thật.
pub fn excluded_from_formats(present_names: &[&str], can_include_dword: Option<u32>) -> bool {
    let has = |name: &str| present_names.iter().any(|p| p.eq_ignore_ascii_case(name));
    is_excluded(&ExcludeInfo {
        exclude_monitor: has(EXCLUDE_MONITOR_FORMAT),
        viewer_ignore: has(VIEWER_IGNORE_FORMAT),
        can_include_history: can_include_dword,
    })
}

/// DWORD đầu tiên (little-endian) của dữ liệu format toàn cục; `None` nếu ngắn hơn 4 byte.
pub fn dword_from_bytes(b: &[u8]) -> Option<u32> {
    (b.len() >= 4).then(|| u32::from_le_bytes([b[0], b[1], b[2], b[3]]))
}

// ---------------------------------------------------------------- màu / thời gian / tìm kiếm (thuần)

/// Nhận mã màu `#RRGGBB` (đúng 6 chữ số hex, bỏ khoảng trắng hai đầu).
pub fn detect_color_hex(text: &str) -> Option<[u8; 3]> {
    let t = text.trim();
    let b = t.as_bytes();
    if b.len() != 7 || b[0] != b'#' || !b[1..].iter().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    let h = |c: u8| -> u8 {
        match c {
            b'0'..=b'9' => c - b'0',
            b'a'..=b'f' => c - b'a' + 10,
            _ => c - b'A' + 10,
        }
    };
    Some([(h(b[1]) << 4) | h(b[2]), (h(b[3]) << 4) | h(b[4]), (h(b[5]) << 4) | h(b[6])])
}

pub fn fmt_relative_time(time: u64, now: u64) -> String {
    let d = now.saturating_sub(time);
    if d < 45 {
        "vừa xong".into()
    } else if d < 3600 {
        format!("{} phút trước", (d / 60).max(1))
    } else if d < 86_400 {
        format!("{} giờ trước", d / 3600)
    } else if d < 30 * 86_400 {
        format!("{} ngày trước", d / 86_400)
    } else {
        let days = d / 86_400;
        format!("{} tháng trước", (days / 30).max(1))
    }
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

fn content_id(kind: ClipKind, bytes: &[u8]) -> String {
    let mut v = Vec::with_capacity(bytes.len() + kind.id().len() + 1);
    v.extend_from_slice(kind.id().as_bytes());
    v.push(0);
    v.extend_from_slice(bytes);
    hash::sha256_hex(&v)[..16].to_string()
}

pub fn entry_from_text(text: &str, now: u64) -> Option<ClipEntry> {
    let text = truncate_utf8(text, MAX_TEXT_BYTES);
    if text.is_empty() {
        return None;
    }
    Some(ClipEntry { id: content_id(ClipKind::Text, text.as_bytes()), kind: ClipKind::Text, text, files: Vec::new(), image: String::new(), pinned: false, time: now })
}

pub fn entry_from_files(files: &[String], now: u64) -> Option<ClipEntry> {
    let files: Vec<String> = files.iter().map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).take(MAX_FILES).collect();
    if files.is_empty() {
        return None;
    }
    let joined = files.join("\u{1}");
    Some(ClipEntry { id: content_id(ClipKind::Files, joined.as_bytes()), kind: ClipKind::Files, text: String::new(), files, image: String::new(), pinned: false, time: now })
}

/// Tên tệp xem trước an toàn: chỉ ASCII hex + `.png`, không có đường dẫn.
pub fn is_safe_preview_name(name: &str) -> bool {
    let Some(stem) = name.strip_suffix(".png") else { return false };
    !stem.is_empty() && stem.len() <= 64 && stem.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn entry_from_preview_png(png_bytes: &[u8], now: u64) -> Option<ClipEntry> {
    if png_bytes.is_empty() {
        return None;
    }
    let id = content_id(ClipKind::Image, png_bytes);
    Some(ClipEntry { id: id.clone(), kind: ClipKind::Image, text: String::new(), files: Vec::new(), image: format!("{id}.png"), pinned: false, time: now })
}

// ---------------------------------------------------------------- kho (thuần, test được)

#[derive(Clone, Debug, Default, PartialEq)]
pub struct ClipStore {
    /// mới nhất trước
    pub entries: Vec<ClipEntry>,
}

impl ClipStore {
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn find(&self, id: &str) -> Option<&ClipEntry> {
        self.entries.iter().find(|e| e.id == id)
    }

    pub fn pinned_count(&self) -> usize {
        self.entries.iter().filter(|e| e.pinned).count()
    }

    /// Thêm mới hoặc đưa nội dung trùng lên đầu (giữ cờ ghim). Trả `true` nếu có thay đổi.
    pub fn upsert(&mut self, mut entry: ClipEntry) -> bool {
        if let Some(pos) = self.entries.iter().position(|e| e.id == entry.id) {
            let mut old = self.entries.remove(pos);
            old.time = entry.time;
            entry = old;
        }
        self.entries.insert(0, entry);
        self.prune();
        true
    }

    fn prune(&mut self) {
        // 1. ghim: tối đa MAX_PINNED, cắt mục ghim cũ nhất nếu vượt
        let mut pinned: Vec<(usize, u64)> = self.entries.iter().enumerate().filter(|(_, e)| e.pinned).map(|(i, e)| (i, e.time)).collect();
        if pinned.len() > MAX_PINNED {
            pinned.sort_by(|a, b| a.1.cmp(&b.1).then_with(|| b.0.cmp(&a.0)));
            let kill: HashSet<usize> = pinned[..pinned.len() - MAX_PINNED].iter().map(|x| x.0).collect();
            let mut i = 0usize;
            self.entries.retain(|_| {
                let keep = !kill.contains(&i);
                i += 1;
                keep
            });
        }
        // 2. chưa ghim: tối đa MAX_UNPINNED + tổng văn bản ≤ MAX_STORE_TEXT_BYTES (cắt cũ nhất trước)
        let mut unpinned: Vec<usize> = self.entries.iter().enumerate().filter(|(_, e)| !e.pinned).map(|(i, _)| i).collect();
        let mut text_total: usize = self.entries.iter().map(|e| e.text.len()).sum();
        while unpinned.len() > MAX_UNPINNED || (text_total > MAX_STORE_TEXT_BYTES && !unpinned.is_empty()) {
            // unpinned đang theo thứ tự mới → cũ; lấy cuối
            let idx = unpinned.pop().unwrap();
            let _ = idx;
            // tìm mục chưa ghim cuối cùng trong entries hiện tại
            if let Some(pos) = self.entries.iter().rposition(|e| !e.pinned) {
                let removed = self.entries.remove(pos);
                text_total = text_total.saturating_sub(removed.text.len());
            } else {
                break;
            }
        }
    }

    pub fn set_pinned(&mut self, id: &str, on: bool) -> bool {
        let Some(e) = self.entries.iter_mut().find(|e| e.id == id) else { return false };
        if e.pinned == on {
            return false;
        }
        e.pinned = on;
        self.prune();
        true
    }

    pub fn toggle_pin(&mut self, id: &str) -> Option<bool> {
        let cur = self.entries.iter().find(|e| e.id == id)?.pinned;
        let new = !cur;
        self.set_pinned(id, new);
        Some(new)
    }

    pub fn remove(&mut self, id: &str) -> Option<ClipEntry> {
        let pos = self.entries.iter().position(|e| e.id == id)?;
        Some(self.entries.remove(pos))
    }

    pub fn clear(&mut self) -> Vec<ClipEntry> {
        std::mem::take(&mut self.entries)
    }

    fn haystack_len(e: &ClipEntry) -> usize {
        match e.kind {
            ClipKind::Text => e.text.len(),
            ClipKind::Files => e.files.iter().map(|f| f.len()).sum::<usize>() + e.files.len().saturating_sub(1),
            // ảnh không có văn bản: tìm được bằng tên loại (ảnh/image/picture/hình)
            ClipKind::Image => "anh image picture hinh".len(),
        }
    }

    /// Bản đã bỏ dấu của nội dung, đệm theo (id, thời gian, độ dài) để không fold lại mỗi lần gõ.
    /// Kiểm tra cache trước khi dựng/fold nội dung (không clone văn bản 200 KB mỗi lần tìm).
    fn folded_haystack(e: &ClipEntry) -> Arc<str> {
        use std::collections::HashMap;
        static CACHE: LazyLock<Mutex<HashMap<(String, u64, usize), Arc<str>>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
        let raw_len = Self::haystack_len(e);
        let key = (e.id.clone(), e.time, raw_len);
        {
            let g = CACHE.lock().unwrap_or_else(|err| err.into_inner());
            if let Some(h) = g.get(&key) {
                return h.clone();
            }
        }
        // fold trực tiếp từ &str (không clone toàn bộ văn bản / danh sách tệp trước)
        let folded: String = match e.kind {
            ClipKind::Text => matcher::fold(&e.text).into_iter().collect(),
            ClipKind::Files => {
                let mut out = String::with_capacity(raw_len);
                for (i, f) in e.files.iter().enumerate() {
                    if i > 0 {
                        out.push('\n');
                    }
                    out.extend(matcher::fold(f));
                }
                out
            }
            ClipKind::Image => "anh image picture hinh".to_string(),
        };
        let mut g = CACHE.lock().unwrap_or_else(|err| err.into_inner());
        if g.len() > 256 {
            g.clear();
        }
        let a: Arc<str> = Arc::from(folded);
        g.insert(key, a.clone());
        a
    }

    /// Tìm trong lịch sử: không phân biệt hoa/thường và dấu (`matcher::fold`), khớp mọi từ của truy vấn
    /// trong nội dung văn bản hoặc đường dẫn tệp. Mục đã ghim đứng trước. Truy vấn rỗng → chỉ mục đã ghim.
    pub fn search(&self, query: &str, limit: usize) -> Vec<&ClipEntry> {
        let fq: String = matcher::fold(query).into_iter().collect();
        let tokens: Vec<&str> = fq.split_whitespace().collect();
        if tokens.is_empty() {
            let mut v: Vec<&ClipEntry> = self.entries.iter().filter(|e| e.pinned).collect();
            v.sort_by(|a, b| b.time.cmp(&a.time));
            v.truncate(limit);
            return v;
        }
        let fq_joined = tokens.join(" ");
        let mut hits: Vec<(i32, u64, &ClipEntry)> = Vec::new();
        for e in &self.entries {
            let hay = Self::folded_haystack(e);
            if tokens.iter().any(|t| !hay.contains(t)) {
                continue;
            }
            let score = if e.pinned { 10_000 } else { 0 }
                + if hay.starts_with(&fq_joined) {
                    400
                } else if hay.contains(&fq_joined) {
                    300
                } else {
                    200
                };
            hits.push((score, e.time, e));
        }
        hits.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| b.1.cmp(&a.1)));
        hits.into_iter().take(limit).map(|(_, _, e)| e).collect()
    }

    /// JSON gọn; mọi trường văn bản do `serde_json` thoát an toàn.
    pub fn to_json(&self) -> String {
        let arr: Vec<serde_json::Value> = self
            .entries
            .iter()
            .map(|e| {
                serde_json::json!({
                    "id": e.id,
                    "kind": e.kind.id(),
                    "text": e.text,
                    "files": e.files,
                    "image": e.image,
                    "pinned": e.pinned,
                    "time": e.time,
                })
            })
            .collect();
        serde_json::json!({ "version": CLIP_VERSION, "entries": arr }).to_string()
    }

    pub fn is_empty_entries(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Parse chịu lỗi: JSON hỏng / sai kiểu → kho rỗng; từng mục sai bị bỏ qua; cắt theo giới hạn.
pub fn parse_store(raw: &str) -> ClipStore {
    let mut out = ClipStore::default();
    let Ok(v) = serde_json::from_str::<serde_json::Value>(raw.trim_start_matches('\u{feff}')) else { return out };
    let Some(arr) = v.get("entries").and_then(|x| x.as_array()) else { return out };
    let mut seen: HashSet<String> = HashSet::new();
    for it in arr {
        let Some(obj) = it.as_object() else { continue };
        let Some(kind) = obj.get("kind").and_then(|x| x.as_str()).and_then(ClipKind::from_id) else { continue };
        let Some(id) = obj.get("id").and_then(|x| x.as_str()).map(str::trim).filter(|id| !id.is_empty() && id.len() <= 64 && id.bytes().all(|b| b.is_ascii_hexdigit())) else { continue };
        let id = id.to_ascii_lowercase();
        let text = obj.get("text").and_then(|x| x.as_str()).map(|t| truncate_utf8(t, MAX_TEXT_BYTES)).unwrap_or_default();
        let files: Vec<String> = obj
            .get("files")
            .and_then(|x| x.as_array())
            .map(|a| a.iter().filter_map(|f| f.as_str()).map(|f| f.trim().to_string()).filter(|f| !f.is_empty()).take(MAX_FILES).collect())
            .unwrap_or_default();
        let image = obj.get("image").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        let image = if is_safe_preview_name(&image) { image } else { String::new() };
        match kind {
            ClipKind::Text if text.is_empty() => continue,
            ClipKind::Files if files.is_empty() => continue,
            ClipKind::Image if image.is_empty() => continue,
            _ => {}
        }
        // chỉ đánh dấu trùng sau khi mục đã hợp lệ → mục hỏng cùng id không che mục tốt phía sau
        if !seen.insert(id.clone()) {
            continue;
        }
        let e = ClipEntry {
            id,
            kind,
            text: if kind == ClipKind::Text { text } else { String::new() },
            files: if kind == ClipKind::Files { files } else { Vec::new() },
            image: if kind == ClipKind::Image { image } else { String::new() },
            pinned: obj.get("pinned").and_then(|x| x.as_bool()).unwrap_or(false),
            time: obj.get("time").and_then(|x| x.as_u64()).unwrap_or(0),
        };
        out.entries.push(e);
    }
    out.prune();
    out
}

// ---------------------------------------------------------------- đường dẫn + cache toàn cục

pub fn data_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("S.ynk")
}

pub fn store_file() -> PathBuf {
    data_dir().join("spot-clip.json")
}

pub fn preview_dir() -> PathBuf {
    data_dir().join("spot-clip")
}

pub fn load_store_from(path: &Path) -> ClipStore {
    match std::fs::read_to_string(path) {
        Ok(raw) if !raw.trim().is_empty() => parse_store(&raw),
        _ => ClipStore::default(),
    }
}

pub fn save_store_to(path: &Path, s: &ClipStore) {
    if let Err(e) = prefs::write_atomic(path, &s.to_json()) {
        crate::settings::perf("spot.log", &format!("luu spot-clip.json loi: {e}"));
    }
}

static GLOBAL: LazyLock<Mutex<Option<Arc<ClipStore>>>> = LazyLock::new(|| Mutex::new(None));
/// Khoá chung cho mọi mutation của kho (read → clone → sửa → lưu → publish), gồm cả luồng capture.
static STORE_LOCK: Mutex<()> = Mutex::new(());

fn lock_store() -> MutexGuard<'static, ()> {
    STORE_LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

/// Ảnh chụp nhanh kho hiện tại (Arc rẻ, không đọc đĩa mỗi lần gõ).
pub fn snapshot() -> Arc<ClipStore> {
    let mut g = GLOBAL.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(s) = g.as_ref() {
        return s.clone();
    }
    let s = Arc::new(load_store_from(&store_file()));
    *g = Some(s.clone());
    s
}

fn replace_global(s: ClipStore) -> Arc<ClipStore> {
    save_store_to(&store_file(), &s);
    let a = Arc::new(s);
    *GLOBAL.lock().unwrap_or_else(|e| e.into_inner()) = Some(a.clone());
    a
}

/// Nạp lại kho từ đĩa (sau khi người dùng sửa file / xoá tay).
pub fn invalidate_cache() {
    let _g = lock_store();
    *GLOBAL.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

// ---------------------------------------------------------------- ghim / xoá / dọn (runtime)

pub fn toggle_pin_runtime(id: &str) -> Option<bool> {
    let _g = lock_store();
    let mut cur = (*snapshot()).clone();
    let res = cur.toggle_pin(id)?;
    let _ = replace_global(cur);
    Some(res)
}

pub fn remove_runtime(id: &str) -> bool {
    let _g = lock_store();
    let mut cur = (*snapshot()).clone();
    let Some(old) = cur.remove(id) else { return false };
    let dir = preview_dir();
    if old.kind == ClipKind::Image {
        let _ = std::fs::remove_file(dir.join(&old.image));
    }
    let _ = replace_global(cur);
    true
}

/// Xoá toàn bộ lịch sử S.ynk (không đụng bộ nhớ tạm hệ thống) và dọn ảnh xem trước.
pub fn clear_runtime() {
    let _g = lock_store();
    let mut cur = (*snapshot()).clone();
    cur.clear();
    let dir = preview_dir();
    for f in std::fs::read_dir(&dir).into_iter().flatten().flatten() {
        if f.path().extension().and_then(|e| e.to_str()).is_some_and(|e| e.eq_ignore_ascii_case("png")) {
            let _ = std::fs::remove_file(f.path());
        }
    }
    let _ = replace_global(cur);
}

/// Kích thước tệp xem trước nếu tồn tại, đọc được và đúng chữ ký PNG; `None` = thiếu/hỏng.
fn preview_file_size(dir: &Path, name: &str) -> Option<u64> {
    if !is_safe_preview_name(name) {
        return None;
    }
    let path = dir.join(name);
    let meta = std::fs::metadata(&path).ok()?;
    if !meta.is_file() || meta.len() == 0 {
        return None;
    }
    let mut f = std::fs::File::open(&path).ok()?;
    let mut sig = [0u8; 8];
    f.read_exact(&mut sig).ok()?;
    is_png(&sig).then_some(meta.len())
}

/// Dọn tệp ảnh mồ côi (không còn mục nào trỏ tới) và giới hạn số tệp / dung lượng ảnh xem trước.
/// Loại cả mục ảnh có tệp xem trước thiếu/không đọc được (kể cả đã ghim). Trả `true` nếu kho bị sửa.
pub fn enforce_preview_budget(store: &mut ClipStore, dir: &Path, max_files: usize, max_bytes: u64) -> bool {
    let mut changed = false;
    // 0. mục ảnh thiếu/hỏng tệp xem trước: loại khỏi kho, không chiếm slot/dung lượng
    let invalid: Vec<(String, String)> = store
        .entries
        .iter()
        .filter(|e| e.kind == ClipKind::Image && preview_file_size(dir, &e.image).is_none())
        .map(|e| (e.id.clone(), e.image.clone()))
        .collect();
    for (id, image) in invalid {
        if store.remove(&id).is_some() {
            changed = true;
        }
        if is_safe_preview_name(&image) {
            let _ = std::fs::remove_file(dir.join(&image));
        }
    }
    // 1. giữ ảnh mới nhất trước; ghim luôn giữ; cắt ảnh chưa ghim vượt hạn mức
    let pin_bytes: u64 = store
        .entries
        .iter()
        .filter(|e| e.kind == ClipKind::Image && e.pinned)
        .map(|e| preview_file_size(dir, &e.image).unwrap_or(0))
        .sum();
    let mut keep_count = store.entries.iter().filter(|e| e.kind == ClipKind::Image && e.pinned).count();
    let mut keep_bytes = pin_bytes;
    let mut remove_ids: Vec<String> = Vec::new();
    for e in store.entries.iter() {
        if e.kind != ClipKind::Image || e.pinned {
            continue;
        }
        let bytes = preview_file_size(dir, &e.image).unwrap_or(0);
        let over = keep_count >= max_files || keep_bytes.saturating_add(bytes) > max_bytes;
        if over {
            remove_ids.push(e.id.clone());
            continue;
        }
        keep_count += 1;
        keep_bytes = keep_bytes.saturating_add(bytes);
    }
    for id in remove_ids {
        if let Some(old) = store.remove(&id) {
            changed = true;
            if old.kind == ClipKind::Image {
                let _ = std::fs::remove_file(dir.join(&old.image));
            }
        }
    }
    // 2. xoá tệp PNG không được mục nào tham chiếu
    let referenced: HashSet<&str> = store.entries.iter().filter(|e| e.kind == ClipKind::Image).map(|e| e.image.as_str()).collect();
    if let Ok(rd) = std::fs::read_dir(dir) {
        for f in rd.flatten() {
            let name = f.file_name().to_string_lossy().to_string();
            let is_png = name.to_ascii_lowercase().ends_with(".png");
            if is_png && !referenced.contains(name.as_str()) {
                let _ = std::fs::remove_file(f.path());
            }
        }
    }
    changed
}

/// Dọn ảnh mồ côi + cắt hạn mức trên kho toàn cục (gọi lúc bật / khởi động).
pub fn maintain_previews() {
    let _g = lock_store();
    let mut cur = (*snapshot()).clone();
    let dir = preview_dir();
    let _ = std::fs::create_dir_all(&dir);
    if enforce_preview_budget(&mut cur, &dir, MAX_PREVIEW_FILES, MAX_PREVIEW_BYTES) {
        let _ = replace_global(cur);
    }
}

// ---------------------------------------------------------------- ảnh: PNG/DIB ↔ RGBA, thu nhỏ

fn is_png(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
}

fn encode_png(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    super::icons::encode_png_rgba(width, height, rgba)
}

/// Giải mã PNG bất kỳ (8-bit, có/không alpha) → RGBA8.
pub fn decode_png_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if !is_png(bytes) {
        return Err("Không phải PNG".into());
    }
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let info = reader.info().clone();
    let (w, h) = (info.width, info.height);
    if w == 0 || h == 0 || w > 8192 || h > 8192 || (w as u64 * h as u64) > MAX_IMAGE_SRC_PIXELS {
        return Err("Kích thước ảnh quá lớn".into());
    }
    let size = reader.output_buffer_size().filter(|n| *n <= MAX_CLIPBOARD_BLOB).ok_or("PNG quá lớn")?;
    let mut buf = vec![0u8; size];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let data = &buf[..frame.buffer_size()];
    let rgba = match frame.color_type {
        png::ColorType::Rgba => data.to_vec(),
        png::ColorType::Rgb => data.chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        png::ColorType::Grayscale => data.iter().flat_map(|&g| [g, g, g, 255]).collect(),
        png::ColorType::GrayscaleAlpha => data.chunks_exact(2).flat_map(|p| [p[0], p[0], p[0], p[1]]).collect(),
        _ => return Err("Kiểu PNG chưa hỗ trợ".into()),
    };
    if rgba.len() != w as usize * h as usize * 4 {
        return Err("PNG thiếu dữ liệu".into());
    }
    Ok((w, h, rgba))
}

/// Header DIB có thuộc dạng `decode_dib_rgba` hỗ trợ không (40+ byte, 24/32-bit BI_RGB).
/// Dùng để quyết định có cần sao chép CF_BITMAP dự phòng không (vd DIB BI_BITFIELDS của .NET).
fn dib_header_usable(bytes: &[u8]) -> bool {
    if bytes.len() < 40 {
        return false;
    }
    let u32_at = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
    let bpp = u16::from_le_bytes([bytes[14], bytes[15]]);
    u32_at(0) >= 40 && u32_at(16) == 0 && (bpp == 24 || bpp == 32)
}

/// Giải mã `CF_DIB` (BITMAPINFOHEADER, 24/32-bit BI_RGB, không nén) → RGBA8.
pub fn decode_dib_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if bytes.len() < 40 {
        return Err("DIB thiếu header".into());
    }
    let u32_at = |o: usize| u32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
    let i32_at = |o: usize| i32::from_le_bytes([bytes[o], bytes[o + 1], bytes[o + 2], bytes[o + 3]]);
    let hdr_size = u32_at(0) as usize;
    let w_i = i32_at(4);
    let h_i = i32_at(8);
    let planes = u16::from_le_bytes([bytes[12], bytes[13]]);
    let bpp = u16::from_le_bytes([bytes[14], bytes[15]]);
    let compression = u32_at(16);
    if hdr_size < 40 || hdr_size > bytes.len() || planes != 1 || compression != 0 || !(bpp == 24 || bpp == 32) {
        return Err("Định dạng DIB chưa hỗ trợ".into());
    }
    let top_down = h_i < 0;
    let (w, h) = (w_i.unsigned_abs(), h_i.unsigned_abs());
    if w == 0 || h == 0 || w > 8192 || h > 8192 || (w as u64 * h as u64) > MAX_IMAGE_SRC_PIXELS {
        return Err("Kích thước DIB không hợp lệ".into());
    }
    let (w, h) = (w as usize, h as usize);
    let stride = ((w * bpp as usize + 31) / 32) * 4;
    let need = stride.checked_mul(h).ok_or("DIB quá lớn")?;
    let pixels = bytes.get(hdr_size..hdr_size + need).ok_or("DIB thiếu dữ liệu")?;
    let mut rgba = vec![0u8; w * h * 4];
    for y in 0..h {
        let src_y = if top_down { y } else { h - 1 - y };
        let row = &pixels[src_y * stride..src_y * stride + stride];
        for x in 0..w {
            let (b, g, r) = match bpp {
                32 => (row[x * 4], row[x * 4 + 1], row[x * 4 + 2]),
                _ => (row[x * 3], row[x * 3 + 1], row[x * 3 + 2]),
            };
            let o = (y * w + x) * 4;
            rgba[o] = r;
            rgba[o + 1] = g;
            rgba[o + 2] = b;
            rgba[o + 3] = 255;
        }
    }
    Ok((w as u32, h as u32, rgba))
}

/// Thu nhỏ (gần đúng, lấy mẫu gần nhất) để cạnh dài ≤ `max_dim`; giữ tỉ lệ; không phóng to.
pub fn downscale_rgba(w: u32, h: u32, rgba: &[u8], max_dim: u32) -> (u32, u32, Vec<u8>) {
    let m = w.max(h);
    if m <= max_dim || w == 0 || h == 0 {
        return (w, h, rgba.to_vec());
    }
    let nw = ((w as u64 * max_dim as u64 / m as u64) as u32).max(1);
    let nh = ((h as u64 * max_dim as u64 / m as u64) as u32).max(1);
    let mut out = vec![0u8; nw as usize * nh as usize * 4];
    for y in 0..nh {
        let sy = (y as u64 * h as u64 / nh as u64) as usize;
        for x in 0..nw {
            let sx = (x as u64 * w as u64 / nw as u64) as usize;
            let s = (sy * w as usize + sx) * 4;
            let d = (y as usize * nw as usize + x as usize) * 4;
            out[d..d + 4].copy_from_slice(&rgba[s..s + 4]);
        }
    }
    (nw, nh, out)
}

/// RGBA → DIB 32-bit BI_RGB (dưới lên, alpha 255 như clipboard ảnh thông thường).
/// Header BITMAPINFOHEADER đủ 40 byte (kể cả 4 trường 0: X/Y PelsPerMeter, ClrUsed, ClrImportant).
fn encode_dib_rgba(w: u32, h: u32, rgba: &[u8]) -> Vec<u8> {
    let mut dib = Vec::with_capacity(40 + rgba.len());
    let hdr = [
        &40u32.to_le_bytes()[..],
        &(w as i32).to_le_bytes(),
        &(h as i32).to_le_bytes(),
        &1u16.to_le_bytes(),
        &32u16.to_le_bytes(),
        &0u32.to_le_bytes(),
        &(rgba.len() as u32).to_le_bytes(),
        &0u32.to_le_bytes(), // biXPelsPerMeter
        &0u32.to_le_bytes(), // biYPelsPerMeter
        &0u32.to_le_bytes(), // biClrUsed
        &0u32.to_le_bytes(), // biClrImportant
    ]
    .concat();
    dib.extend_from_slice(&hdr);
    let row = w as usize * 4;
    for y in (0..h as usize).rev() {
        for px in rgba[y * row..(y + 1) * row].chunks_exact(4) {
            dib.extend_from_slice(&[px[2], px[1], px[0], 255]);
        }
    }
    dib
}

/// Tạo kho ảnh xem trước PNG ≤ 256 px từ RGBA gốc (thuần, test được).
pub fn preview_png_from_rgba(w: u32, h: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    if w == 0 || h == 0 || rgba.len() != w as usize * h as usize * 4 {
        return Err("Ảnh không hợp lệ".into());
    }
    let (nw, nh, small) = downscale_rgba(w, h, rgba, MAX_PREVIEW_DIM);
    encode_png(nw, nh, &small)
}

// ---------------------------------------------------------------- Win32 clipboard

fn format_registered(name: &str) -> u32 {
    let w = crate::util::wide(name);
    unsafe { windows::Win32::System::DataExchange::RegisterClipboardFormatW(windows::core::PCWSTR(w.as_ptr())) }
}

fn open_clipboard_retry() -> Result<(), String> {
    use windows::Win32::System::DataExchange::OpenClipboard;
    for _ in 0..10 {
        if unsafe { OpenClipboard(None) }.is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err("Clipboard đang bị ứng dụng khác giữ".into())
}

unsafe fn read_global_handle(handle: windows::Win32::Foundation::HANDLE) -> Option<Vec<u8>> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    let g = HGLOBAL(handle.0);
    let size = GlobalSize(g);
    if size == 0 || size > MAX_CLIPBOARD_BLOB {
        return None;
    }
    let p = GlobalLock(g);
    if p.is_null() {
        return None;
    }
    let out = std::slice::from_raw_parts(p as *const u8, size).to_vec();
    let _ = GlobalUnlock(g);
    Some(out)
}

unsafe fn read_format(fmt: u32) -> Option<Vec<u8>> {
    use windows::Win32::System::DataExchange::GetClipboardData;
    let h = GetClipboardData(fmt).ok()?;
    read_global_handle(h)
}

fn read_dib_bytes(bytes: &[u8]) -> Option<Vec<u8>> {
    decode_dib_rgba(bytes).ok().and_then(|(w, h, rgba)| preview_png_from_rgba(w, h, &rgba).ok())
}

enum Captured {
    Text(String),
    Files(Vec<String>),
    /// PNG xem trước ≤ 256 px
    Image(Vec<u8>),
}

/// Copy pixel RGBA từ `HBITMAP` (CF_BITMAP) qua `GetDIBits` (gọi khi clipboard còn mở);
/// việc thu nhỏ/mã hoá PNG làm sau khi đã đóng clipboard.
fn rgba_from_hbitmap(h: windows::Win32::Foundation::HANDLE) -> Option<(u32, u32, Vec<u8>)> {
    use windows::Win32::Graphics::Gdi::{GetDC, GetDIBits, GetObjectW, ReleaseDC, BITMAP, BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS, HBITMAP, HGDIOBJ};
    unsafe {
        let hb = HBITMAP(h.0);
        let mut bm = BITMAP::default();
        if GetObjectW(HGDIOBJ(hb.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut core::ffi::c_void)) == 0 {
            return None;
        }
        let (w, hh) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || hh <= 0 || w > 8192 || hh > 8192 || (w as u64 * hh as u64) > MAX_IMAGE_SRC_PIXELS {
            return None;
        }
        let hdc = GetDC(None);
        if hdc.0.is_null() {
            return None;
        }
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: hh, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let (ws, hs) = (w as usize, hh as usize);
        let mut buf = vec![0u8; ws * hs * 4];
        let lines = GetDIBits(hdc, hb, 0, hh as u32, Some(buf.as_mut_ptr() as *mut core::ffi::c_void), &mut bi, DIB_RGB_COLORS);
        ReleaseDC(None, hdc);
        if lines == 0 {
            return None;
        }
        let mut rgba = vec![0u8; ws * hs * 4];
        for y in 0..hs {
            let sy = hs - 1 - y;
            for x in 0..ws {
                let s = (sy * ws + x) * 4;
                let d = (y * ws + x) * 4;
                rgba[d] = buf[s + 2];
                rgba[d + 1] = buf[s + 1];
                rgba[d + 2] = buf[s];
                rgba[d + 3] = 255;
            }
        }
        Some((w as u32, hh as u32, rgba))
    }
}

/// Kết quả một lần đọc clipboard: `Busy` là lỗi tạm thời (Open/GetClipboardData) → giữ `last_seq`
/// để nhịp sau thử lại; `Skipped` (rỗng / bị loại trừ / không hỗ trợ) thì bỏ qua và tiến seq.
enum ClipboardRead {
    Captured(Captured),
    Skipped,
    Busy,
}

/// Chỉ cập nhật `last_seq` khi không phải `Busy` (thuần, test được).
fn advance_seq(last_seq: u32, seq: u32, res: &ClipboardRead) -> u32 {
    match res {
        ClipboardRead::Busy => last_seq,
        ClipboardRead::Captured(_) | ClipboardRead::Skipped => seq,
    }
}

enum RawClipboard {
    Text(String),
    Files(Vec<String>),
    ImageCandidates { png: Option<Vec<u8>>, dib: Option<Vec<u8>>, bitmap: Option<(u32, u32, Vec<u8>)> },
}

fn preview_from_raw(raw: RawClipboard) -> Option<Captured> {
    match raw {
        RawClipboard::Text(s) => (!s.is_empty()).then_some(Captured::Text(s)),
        RawClipboard::Files(f) => (!f.is_empty()).then_some(Captured::Files(f)),
        RawClipboard::ImageCandidates { png, dib, bitmap } => {
            if let Some(bytes) = png {
                if let Ok((w, h, rgba)) = decode_png_rgba(&bytes) {
                    if let Ok(p) = preview_png_from_rgba(w, h, &rgba) {
                        return Some(Captured::Image(p));
                    }
                }
            }
            if let Some(bytes) = dib {
                if let Some(p) = read_dib_bytes(&bytes) {
                    return Some(Captured::Image(p));
                }
            }
            if let Some((w, h, rgba)) = bitmap {
                if let Ok(p) = preview_png_from_rgba(w, h, &rgba) {
                    return Some(Captured::Image(p));
                }
            }
            None
        }
    }
}

/// Đọc clipboard hiện tại: sao chép dữ liệu thô (bytes/pixel) trong lúc clipboard mở, đóng clipboard
/// NGAY rồi mới giải mã PNG/DIB, thu nhỏ và mã hoá PNG xem trước (không giữ khoá clipboard lâu).
fn read_clipboard_once() -> ClipboardRead {
    if open_clipboard_retry().is_err() {
        return ClipboardRead::Busy;
    }
    let raw = {
        let _guard = ClipboardGuard;
        unsafe { read_clipboard_raw_inner() }
    };
    match raw {
        Err(()) => ClipboardRead::Busy,
        Ok(None) => ClipboardRead::Skipped,
        Ok(Some(raw)) => match preview_from_raw(raw) {
            Some(c) => ClipboardRead::Captured(c),
            None => ClipboardRead::Skipped,
        },
    }
}

unsafe fn read_clipboard_raw_inner() -> Result<Option<RawClipboard>, ()> {
    use windows::Win32::System::DataExchange::IsClipboardFormatAvailable;
    unsafe {
        let f_excl = format_registered(EXCLUDE_MONITOR_FORMAT);
        let f_view = format_registered(VIEWER_IGNORE_FORMAT);
        let f_can = format_registered(CAN_INCLUDE_FORMAT);
        let has = |f: u32| f != 0 && IsClipboardFormatAvailable(f).is_ok();
        let can = if has(f_can) { read_format_res(f_can)?.and_then(|b| dword_from_bytes(&b)) } else { None };
        let info = ExcludeInfo { exclude_monitor: has(f_excl), viewer_ignore: has(f_view), can_include_history: can };
        if is_excluded(&info) {
            return Ok(None);
        }
        if has(15) {
            // CF_HDROP
            use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
            let h = windows::Win32::System::DataExchange::GetClipboardData(15).map_err(|_| ())?;
            let hd = HDROP(h.0);
            let count = DragQueryFileW(hd, u32::MAX, None);
            let mut files: Vec<String> = Vec::new();
            for i in 0..count.min(MAX_FILES as u32) {
                let n = DragQueryFileW(hd, i, None) as usize;
                if n == 0 {
                    continue;
                }
                let mut buf = vec![0u16; n + 1];
                let got = DragQueryFileW(hd, i, Some(&mut buf)) as usize;
                if got == 0 {
                    continue;
                }
                let s = String::from_utf16_lossy(&buf[..got.min(n)]);
                if !s.trim().is_empty() {
                    files.push(s);
                }
            }
            return Ok((!files.is_empty()).then_some(RawClipboard::Files(files)));
        }
        if IsClipboardFormatAvailable(13).is_ok() {
            let b = read_format_res(13)?.ok_or(())?;
            let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let n = u.iter().position(|&c| c == 0).unwrap_or(u.len());
            let s = String::from_utf16_lossy(&u[..n]);
            return Ok((!s.is_empty()).then_some(RawClipboard::Text(s)));
        }
        // ảnh: sao chép thô PNG gốc / CF_DIB / pixel CF_BITMAP trong lúc mở; giải mã sau khi đóng
        let png_fmt = format_registered("PNG");
        let png = if png_fmt != 0 && IsClipboardFormatAvailable(png_fmt).is_ok() { read_format_res(png_fmt)? } else { None };
        let dib = if IsClipboardFormatAvailable(8).is_ok() { read_format_res(8)? } else { None };
        // DIB không hỗ trợ (vd BI_BITFIELDS) → vẫn sao chép CF_BITMAP dự phòng trong lúc mở
        let need_bitmap = png.is_none() && dib.as_deref().is_none_or(|b| !dib_header_usable(b));
        let bitmap = if need_bitmap && IsClipboardFormatAvailable(2).is_ok() {
            let h = windows::Win32::System::DataExchange::GetClipboardData(2).map_err(|_| ())?;
            rgba_from_hbitmap(h)
        } else {
            None
        };
        if png.is_none() && dib.is_none() && bitmap.is_none() {
            return Ok(None);
        }
        Ok(Some(RawClipboard::ImageCandidates { png, dib, bitmap }))
    }
}

unsafe fn read_format_res(fmt: u32) -> Result<Option<Vec<u8>>, ()> {
    use windows::Win32::Foundation::HGLOBAL;
    use windows::Win32::System::DataExchange::GetClipboardData;
    use windows::Win32::System::Memory::{GlobalLock, GlobalSize, GlobalUnlock};
    unsafe {
        let h = GetClipboardData(fmt).map_err(|_| ())?;
        let g = HGLOBAL(h.0);
        let size = GlobalSize(g);
        if size == 0 || size > MAX_CLIPBOARD_BLOB {
            return Ok(None);
        }
        let p = GlobalLock(g);
        if p.is_null() {
            return Err(());
        }
        let out = std::slice::from_raw_parts(p as *const u8, size).to_vec();
        let _ = GlobalUnlock(g);
        Ok(Some(out))
    }
}

fn put_global(fmt: u32, data: &[u8]) -> Result<(), String> {
    use windows::Win32::Foundation::{GlobalFree, HANDLE};
    use windows::Win32::System::DataExchange::SetClipboardData;
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    unsafe {
        let g = GlobalAlloc(GMEM_MOVEABLE, data.len().max(1)).map_err(|e| format!("Không cấp bộ nhớ clipboard: {e}"))?;
        let p = GlobalLock(g);
        if p.is_null() {
            let _ = GlobalFree(Some(g));
            return Err("Không khoá được bộ nhớ clipboard".into());
        }
        if !data.is_empty() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), p as *mut u8, data.len());
        }
        let _ = GlobalUnlock(g);
        // Thành công thì hệ thống sở hữu HGLOBAL; lỗi phải tự GlobalFree để không rò
        if let Err(e) = SetClipboardData(fmt, Some(HANDLE(g.0))) {
            let _ = GlobalFree(Some(g));
            return Err(format!("Không đặt được dữ liệu clipboard: {e}"));
        }
        Ok(())
    }
}

static SUPPRESS_ID: Mutex<Option<String>> = Mutex::new(None);

fn suppress_next(id: &str) {
    *SUPPRESS_ID.lock().unwrap_or_else(|e| e.into_inner()) = Some(id.to_string());
}

fn take_suppress_matches(id: &str) -> bool {
    let mut g = SUPPRESS_ID.lock().unwrap_or_else(|e| e.into_inner());
    if g.as_deref() == Some(id) {
        *g = None;
        true
    } else {
        false
    }
}

fn clear_suppress() {
    *SUPPRESS_ID.lock().unwrap_or_else(|e| e.into_inner()) = None;
}

/// Đóng clipboard chắc chắn trên mọi đường thoát sau khi đã mở.
struct ClipboardGuard;
impl Drop for ClipboardGuard {
    fn drop(&mut self) {
        unsafe {
            let _ = windows::Win32::System::DataExchange::CloseClipboard();
        }
    }
}

/// Dữ liệu clipboard đã chuẩn bị xong (mọi đọc file/giải mã PNG/encode DIB xong trước khi mở khoá).
enum ClipboardPayload {
    Text(Vec<u8>),
    Files(Vec<u8>),
    Image { dib: Vec<u8>, png: Vec<u8> },
}

/// Chuẩn bị payload thuần (không mở clipboard): lỗi đọc/giải mã trả `Err` trước khi khoá clipboard.
fn prepare_clipboard_payload(entry: &ClipEntry, preview: &Path) -> Result<ClipboardPayload, String> {
    match entry.kind {
        ClipKind::Text => {
            let w: Vec<u16> = entry.text.encode_utf16().chain(std::iter::once(0)).collect();
            let mut bytes = Vec::with_capacity(w.len() * 2);
            for u in w {
                bytes.extend_from_slice(&u.to_le_bytes());
            }
            Ok(ClipboardPayload::Text(bytes))
        }
        ClipKind::Files => {
            let mut wide: Vec<u16> = Vec::new();
            for f in entry.files.iter().take(MAX_FILES) {
                wide.extend(f.encode_utf16());
                wide.push(0);
            }
            wide.push(0);
            let mut buf = Vec::with_capacity(20 + wide.len() * 2);
            buf.extend_from_slice(&20u32.to_le_bytes()); // pFiles
            buf.extend_from_slice(&0i32.to_le_bytes()); // pt.x
            buf.extend_from_slice(&0i32.to_le_bytes()); // pt.y
            buf.extend_from_slice(&0i32.to_le_bytes()); // fNC
            buf.extend_from_slice(&1i32.to_le_bytes()); // fWide
            for u in wide {
                buf.extend_from_slice(&u.to_le_bytes());
            }
            Ok(ClipboardPayload::Files(buf))
        }
        ClipKind::Image => {
            if !is_safe_preview_name(&entry.image) {
                return Err("Tên tệp ảnh xem trước không hợp lệ".into());
            }
            let path = preview.join(&entry.image);
            let png = std::fs::read(&path).map_err(|e| format!("Không đọc được ảnh xem trước: {e}"))?;
            let (w, h, rgba) = decode_png_rgba(&png)?;
            let dib = encode_dib_rgba(w, h, &rgba);
            Ok(ClipboardPayload::Image { dib, png })
        }
    }
}

/// Đặt lại một mục lịch sử lên clipboard (văn bản / tệp / ảnh xem trước PNG+DIB).
/// Chuẩn bị đủ dữ liệu TRƯỚC khi mở clipboard; `ClipboardGuard` luôn đóng khoá; lỗi lan ra ngoài.
/// Ghi nhớ mã băm để luồng theo dõi bỏ qua đúng lần này (tránh vòng lặp).
pub fn write_entry_to_clipboard(entry: &ClipEntry) -> Result<(), String> {
    use windows::Win32::System::DataExchange::EmptyClipboard;
    let payload = prepare_clipboard_payload(entry, &preview_dir())?;
    suppress_next(&entry.id);
    let r = (|| -> Result<(), String> {
        open_clipboard_retry()?;
        let _guard = ClipboardGuard;
        unsafe {
            EmptyClipboard().map_err(|e| format!("Không xoá được clipboard cũ: {e}"))?;
        }
        match payload {
            ClipboardPayload::Text(bytes) => put_global(13, &bytes)?,
            ClipboardPayload::Files(bytes) => put_global(15, &bytes)?,
            ClipboardPayload::Image { dib, png } => {
                put_global(8, &dib)?;
                let f = format_registered("PNG");
                if f != 0 {
                    put_global(f, &png)?;
                }
            }
        }
        Ok(())
    })();
    if r.is_err() {
        clear_suppress();
    }
    r
}

/// Đọc nhanh văn bản clipboard hiện tại (dùng cho Ctrl+V trong ô tìm kiếm nếu cần).
pub fn read_text_now() -> Option<String> {
    use windows::Win32::System::DataExchange::IsClipboardFormatAvailable;
    open_clipboard_retry().ok()?;
    let _guard = ClipboardGuard;
    let res = unsafe {
        if IsClipboardFormatAvailable(13).is_ok() {
            read_format(13).and_then(|b| {
                let u: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let n = u.iter().position(|&c| c == 0).unwrap_or(u.len());
                Some(String::from_utf16_lossy(&u[..n]))
            })
        } else {
            None
        }
    };
    res
}

// ---------------------------------------------------------------- luồng theo dõi nền

static RUNNING: AtomicBool = AtomicBool::new(false);
static RUN_GEN: AtomicU64 = AtomicU64::new(0);

pub fn is_capturing() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

/// Bật/tắt theo dõi clipboard. Tắt chỉ dừng lắng nghe; lịch sử đã lưu vẫn giữ tới khi người dùng xoá.
pub fn configure(enabled: bool) {
    if enabled {
        start_capture();
    } else {
        stop_capture();
    }
}

/// Ghi tệp PNG xem trước bằng file tạm duy nhất + rename; chỉ trả `Ok` sau khi tệp tồn tại đọc được.
/// Trả `(entry, created)` — `created = true` nếu tệp do lần này ghi (dùng dọn nếu bị huỷ giữa chừng).
fn write_preview_file(dir: &Path, png: &[u8], now: u64) -> Result<(ClipEntry, bool), String> {
    static PREVIEW_TMP_SEQ: AtomicU64 = AtomicU64::new(0);
    let e = entry_from_preview_png(png, now).ok_or("PNG xem trước rỗng")?;
    std::fs::create_dir_all(dir).map_err(|err| format!("Không tạo được thư mục ảnh xem trước: {err}"))?;
    let want_len = png.len() as u64;
    if preview_file_size(dir, &e.image) == Some(want_len) {
        return Ok((e, false));
    }
    let seq = PREVIEW_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = dir.join(format!("{}.{}.{seq}.tmp", e.image, std::process::id()));
    let res = (|| -> std::io::Result<()> {
        std::fs::write(&tmp, png)?;
        std::fs::rename(&tmp, dir.join(&e.image))
    })();
    if let Err(err) = res {
        let _ = std::fs::remove_file(&tmp);
        return Err(format!("Không ghi được ảnh xem trước: {err}"));
    }
    // xác nhận lại sau khi ghi: tệp phải tồn tại, đúng PNG và đủ kích thước
    if preview_file_size(dir, &e.image) != Some(want_len) {
        let _ = std::fs::remove_file(dir.join(&e.image));
        return Err("Ảnh xem trước ghi xong nhưng không đọc lại được".into());
    }
    Ok((e, true))
}

pub fn start_capture() {
    if RUNNING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        return;
    }
    let gen = RUN_GEN.fetch_add(1, Ordering::SeqCst) + 1;
    let _ = snapshot(); // nạp sẵn kho
    let spawned = std::thread::Builder::new().name("synk-clip".into()).spawn(move || {
        use windows::Win32::System::DataExchange::GetClipboardSequenceNumber;
        let mut last_seq = unsafe { GetClipboardSequenceNumber() };
        let alive = || RUNNING.load(Ordering::SeqCst) && RUN_GEN.load(Ordering::SeqCst) == gen;
        while alive() {
            for _ in 0..(POLL_MS / 50) {
                if !alive() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(50));
            }
            if !alive() {
                break;
            }
            let seq = unsafe { GetClipboardSequenceNumber() };
            if seq == last_seq {
                continue;
            }
            let outcome = read_clipboard_once();
            // Busy (clipboard bận / GetClipboardData lỗi tạm thời) → giữ last_seq để nhịp sau thử lại
            last_seq = advance_seq(last_seq, seq, &outcome);
            let ClipboardRead::Captured(cap) = outcome else { continue };
            if !alive() {
                return;
            }
            let now = prefs::now_secs();
            let (mut e, image_created) = match cap {
                Captured::Text(t) => match entry_from_text(&t, now) {
                    Some(e) => (e, false),
                    None => continue,
                },
                Captured::Files(f) => match entry_from_files(&f, now) {
                    Some(e) => (e, false),
                    None => continue,
                },
                Captured::Image(png) => {
                    // kiểm tra sống ngay trước khi ghi file (tắt giữa chừng → không ghi thêm)
                    if !alive() {
                        return;
                    }
                    let dir = preview_dir();
                    match write_preview_file(&dir, &png, now) {
                        Ok(pair) => pair,
                        Err(_) => continue, // ghi ảnh lỗi → không lưu mục
                    }
                }
            };
            let old = snapshot();
            {
                let _g = lock_store();
                if !alive() {
                    if image_created && old.find(&e.id).is_none() {
                        let _ = std::fs::remove_file(preview_dir().join(&e.image));
                    }
                    return;
                }
                // bỏ qua đúng một lần bản ghi do chính S.ynk vừa đặt lại; clipboard đã bị
                // thay bởi nội dung khác thì bỏ dấu ức chế cũ để không nuốt nhầm lần sao chép sau
                if take_suppress_matches(&e.id) {
                    continue;
                }
                clear_suppress();
                let mut store = (*snapshot()).clone();
                // giữ cờ ghim khi trùng nội dung
                e.pinned = store.find(&e.id).is_some_and(|x| x.pinned);
                let mut changed = store.upsert(e.clone());
                let dir = preview_dir();
                if enforce_preview_budget(&mut store, &dir, MAX_PREVIEW_FILES, MAX_PREVIEW_BYTES) {
                    changed = true;
                }
                if changed {
                    // kiểm tra lại ngay trước khi công bố: tắt giữa chừng thì không ghi gì thêm
                    if !alive() {
                        if image_created && old.find(&e.id).is_none() {
                            let _ = std::fs::remove_file(preview_dir().join(&e.image));
                        }
                        return;
                    }
                    let _ = replace_global(store);
                }
            }
        }
    });
    if spawned.is_err() {
        RUNNING.store(false, Ordering::SeqCst);
        RUN_GEN.fetch_add(1, Ordering::SeqCst);
    }
}

pub fn stop_capture() {
    RUNNING.store(false, Ordering::SeqCst);
    RUN_GEN.fetch_add(1, Ordering::SeqCst);
    // chờ commit đang dở (nếu có) kết thúc dưới cùng khoá store → sau khi hàm trả về không còn ghi thêm
    let _g = lock_store();
    clear_suppress();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("synk-clip-test-{tag}-{}-{}", std::process::id(), prefs::now_secs()));
        let _ = std::fs::create_dir_all(&d);
        d
    }

    #[test]
    fn exclusion_format_rules() {
        assert!(!excluded_from_formats(&[], None));
        assert!(!excluded_from_formats(&["CF_UNICODETEXT"], Some(1)));
        assert!(excluded_from_formats(&[EXCLUDE_MONITOR_FORMAT], None));
        assert!(excluded_from_formats(&["excludeclipboardcontentfrommonitorprocessing"], None));
        assert!(excluded_from_formats(&[VIEWER_IGNORE_FORMAT], Some(1)));
        assert!(excluded_from_formats(&[], Some(0)));
        assert!(is_excluded(&ExcludeInfo { can_include_history: Some(0), ..Default::default() }));
        assert!(!is_excluded(&ExcludeInfo { can_include_history: Some(1), ..Default::default() }));
        assert_eq!(dword_from_bytes(&[0, 0, 0, 0]), Some(0));
        assert_eq!(dword_from_bytes(&[1, 0, 0, 0, 9]), Some(1));
        assert_eq!(dword_from_bytes(&[1, 2]), None);
    }

    #[test]
    fn color_detection_and_relative_time() {
        assert_eq!(detect_color_hex(" #ff00Aa \n"), Some([255, 0, 170]));
        assert_eq!(detect_color_hex("#000000"), Some([0, 0, 0]));
        assert!(detect_color_hex("#fff").is_none());
        assert!(detect_color_hex("ff0000").is_none());
        assert!(detect_color_hex("#gg0000").is_none());
        assert!(detect_color_hex("xin chào").is_none());
        let now = 1_000_000;
        assert_eq!(fmt_relative_time(now - 5, now), "vừa xong");
        assert_eq!(fmt_relative_time(now - 120, now), "2 phút trước");
        assert_eq!(fmt_relative_time(now - 7200, now), "2 giờ trước");
        assert_eq!(fmt_relative_time(now - 2 * 86400, now), "2 ngày trước");
        assert_eq!(fmt_relative_time(now + 50, now), "vừa xong");
    }

    #[test]
    fn store_dedupe_moves_to_top_and_preserves_pin() {
        let mut s = ClipStore::default();
        let a = entry_from_text("một", 1).unwrap();
        let b = entry_from_text("hai", 0).unwrap();
        let mut a2 = entry_from_text("một", 0).unwrap();
        assert_eq!(a.id, a2.id);
        a2.time = 5;
        assert!(s.upsert(a));
        assert!(s.upsert(b));
        assert!(s.upsert(a2));
        assert_eq!(s.entries.len(), 2);
        assert_eq!(s.entries[0].text, "một");
        assert_eq!(s.entries[0].time, 5);
        assert_eq!(s.entries[1].text, "hai");
        // ghim rồi sao chép lại: vẫn ghim, lên đầu
        let id = s.entries[0].id.clone();
        assert_eq!(s.toggle_pin(&id), Some(true));
        let again = entry_from_text("một", 9).unwrap();
        s.upsert(again);
        assert_eq!(s.entries[0].text, "một");
        assert!(s.entries[0].pinned);
        assert_eq!(s.toggle_pin(&id), Some(false));
    }

    #[test]
    fn caps_pin_survival_and_oldest_prune() {
        let mut s = ClipStore::default();
        let first = entry_from_text("mục-0", 0).unwrap();
        s.upsert(first);
        let pinned_id = s.entries[0].id.clone();
        s.set_pinned(&pinned_id, true);
        for i in 1..(MAX_UNPINNED + 25) {
            s.upsert(entry_from_text(&format!("mục-{i}"), i as u64).unwrap());
        }
        let unpinned = s.entries.iter().filter(|e| !e.pinned).count();
        assert_eq!(unpinned, MAX_UNPINNED, "chỉ cắt mục chưa ghim");
        assert!(s.find(&pinned_id).is_some_and(|e| e.pinned), "mục ghim sống sót");
        assert!(s.entries.iter().all(|e| e.text != "mục-1"), "mục chưa ghim cũ nhất bị cắt");
        assert!(s.entries.iter().any(|e| e.text == format!("mục-{}", MAX_UNPINNED + 24)));
        // ghim quá MAX_PINNED → cắt mục ghim cũ nhất
        let mut p = ClipStore::default();
        for i in 0..(MAX_PINNED + 5) {
            let mut e = entry_from_text(&format!("ghim-{i}"), i as u64).unwrap();
            e.pinned = true;
            p.upsert(e);
        }
        assert_eq!(p.pinned_count(), MAX_PINNED);
        assert!(!p.entries.iter().any(|e| e.text == "ghim-0"));
        assert!(p.entries.iter().any(|e| e.text == format!("ghim-{}", MAX_PINNED + 4)));
    }

    #[test]
    fn large_text_cap_total_and_remove_clear() {
        let mut s = ClipStore::default();
        let big = "x".repeat(MAX_TEXT_BYTES);
        for i in 0..(MAX_STORE_TEXT_BYTES / MAX_TEXT_BYTES + 6) {
            let mut t = big.clone();
            let p = format!("{i:02}");
            t.replace_range(..2, &p);
            s.upsert(entry_from_text(&t, i as u64).unwrap());
        }
        let total: usize = s.entries.iter().map(|e| e.text.len()).sum();
        assert!(total <= MAX_STORE_TEXT_BYTES, "tổng văn bản {total} vượt trần");
        assert!(s.entries.len() < MAX_UNPINNED, "mục cũ bị cắt sớm vì dung lượng");
        let id = s.entries[0].id.clone();
        assert!(s.remove(&id).is_some());
        assert!(s.find(&id).is_none());
        let before = s.len();
        assert_eq!(s.clear().len(), before);
        assert!(s.is_empty());
        // cắt văn bản quá dài an toàn UTF-8
        let long = "ệ".repeat(MAX_TEXT_BYTES);
        let e = entry_from_text(&long, 0).unwrap();
        assert!(e.text.len() <= MAX_TEXT_BYTES);
        assert!(e.text.len() > MAX_TEXT_BYTES - 4);
    }

    #[test]
    fn lenient_parse_and_roundtrip_atomic() {
        let mut s = ClipStore::default();
        s.upsert(entry_from_text("Xin chào\nDòng 2", 10).unwrap());
        s.upsert(entry_from_files(&[r"C:\a b\x.txt".into(), r"D:\y.png".into()], 20).unwrap());
        let png = preview_png_from_rgba(2, 2, &[255, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 9, 9, 9, 255]).unwrap();
        s.upsert(entry_from_preview_png(&png, 30).unwrap());
        let id = s.entries[0].id.clone();
        s.set_pinned(&id, true);
        let json = s.to_json();
        let back = parse_store(&json);
        assert_eq!(back, s);
        assert_eq!(parse_store("không phải json"), ClipStore::default());
        assert_eq!(parse_store("[]"), ClipStore::default());
        let bad = r#"{"version":9,"entries":[{"id":"abc","kind":"text","text":"ok","time":3,"pinned":true},{"id":"x/y","kind":"text","text":"bad id"},{"id":"ff","kind":"lạ","text":"x"},{"id":"aa","kind":"image","image":"../x.png"},{"id":"bb","kind":"files","files":[]},{"id":"cc","kind":"text"},{"id":"dd","kind":"files","files":["C:\\x"],"text":"bỏ"}]}"#;
        let q = parse_store(bad);
        assert_eq!(q.entries.len(), 2);
        assert_eq!(q.entries[0].text, "ok");
        assert!(q.entries[0].pinned);
        assert_eq!(q.entries[1].kind, ClipKind::Files);
        assert!(q.entries[1].text.is_empty());
        // ghi nguyên tử
        let dir = tmp_dir("store");
        let path = dir.join("spot-clip.json");
        save_store_to(&path, &s);
        assert_eq!(load_store_from(&path), s);
        assert!(!dir.join("spot-clip.json.tmp").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn preview_budget_prunes_oldest_and_orphans() {
        let dir = tmp_dir("budget");
        let mut s = ClipStore::default();
        let mut pngs = Vec::new();
        for i in 0..6u8 {
            let rgba = vec![i, 2, 3, 255];
            let png = preview_png_from_rgba(1, 1, &rgba).unwrap();
            let e = entry_from_preview_png(&png, i as u64).unwrap();
            let _ = std::fs::write(dir.join(&e.image), &png);
            pngs.push((e.id.clone(), e.image.clone(), png.len() as u64));
            s.upsert(e);
        }
        // ghim ảnh cũ nhất
        s.set_pinned(&pngs[0].0, true);
        // tệp mồ côi
        let orphan = dir.join("deadbeef.png");
        let _ = std::fs::write(&orphan, b"x");
        let changed = enforce_preview_budget(&mut s, &dir, 3, u64::MAX);
        assert!(changed);
        assert_eq!(s.entries.iter().filter(|e| e.kind == ClipKind::Image).count(), 3);
        assert!(s.find(&pngs[0].0).is_some(), "ảnh ghim được giữ");
        assert!(s.find(&pngs[5].0).is_some(), "ảnh mới nhất được giữ");
        assert!(!orphan.exists(), "tệp mồ côi bị xoá");
        // giới hạn dung lượng: 1 ảnh mới nhất không ghim nếu trần = 0 byte
        let mut s2 = ClipStore::default();
        for i in 0..3u8 {
            let png = preview_png_from_rgba(1, 1, &[i, 0, 0, 255]).unwrap();
            let e = entry_from_preview_png(&png, i as u64).unwrap();
            let _ = std::fs::write(dir.join(&e.image), &png);
            s2.upsert(e);
        }
        assert!(enforce_preview_budget(&mut s2, &dir, 10, 0));
        assert!(s2.entries.iter().filter(|e| e.kind == ClipKind::Image).count() <= 1, "chỉ có thể giữ tối đa 1 ảnh vượt trần đầu tiên");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn search_fold_pinned_first_and_empty_query() {
        let mut s = ClipStore::default();
        s.upsert(entry_from_text("Báo cáo cuối năm", 1).unwrap());
        s.upsert(entry_from_text("Xin chào thế giới", 2).unwrap());
        s.upsert(entry_from_files(&[r"C:\Users\A\bao-cao.pdf".into()], 3).unwrap());
        let png = preview_png_from_rgba(1, 1, &[9, 8, 7, 255]).unwrap();
        s.upsert(entry_from_preview_png(&png, 4).unwrap());
        let id_old = s.entries.iter().find(|e| e.text == "Báo cáo cuối năm").unwrap().id.clone();
        s.set_pinned(&id_old, true);
        let r = s.search("bao cao", 8);
        assert_eq!(r.len(), 2, "ảnh không khớp 'bao cao'");
        assert!(r[0].pinned, "mục ghim đứng trước");
        assert!(s.search("BAO CAO PDF", 8).iter().any(|e| e.kind == ClipKind::Files));
        assert!(s.search("khong co", 8).is_empty());
        let r = s.search("  ", 8);
        assert_eq!(r.len(), 1);
        assert!(r[0].pinned);
        assert!(s.search("chao", 8).iter().any(|e| e.text.contains("chào")));
        // ảnh tìm được theo tên loại, cả có dấu
        assert!(s.search("anh", 8).iter().any(|e| e.kind == ClipKind::Image));
        assert!(s.search("HÌNH", 8).iter().any(|e| e.kind == ClipKind::Image));
        assert!(s.search("image", 8).iter().any(|e| e.kind == ClipKind::Image));
    }

    #[test]
    fn image_pipeline_dib_preview_and_caps() {
        // 2×2 RGBA → PNG → giải lại
        let rgba = [255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255];
        let png = preview_png_from_rgba(2, 2, &rgba).unwrap();
        let (w, h, back) = decode_png_rgba(&png).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(back, rgba);
        let e = entry_from_preview_png(&png, 1).unwrap();
        assert_eq!(e.kind, ClipKind::Image);
        assert!(is_safe_preview_name(&e.image));
        assert!(!is_safe_preview_name("../x.png"));
        assert!(!is_safe_preview_name("xy.png"));
        // DIB 24-bit 2×2 dưới lên (BGR), hàng đệm 4 byte: 2 px × 3 = 6 → đệm 2
        let mut dib = vec![0u8; 40 + 2 * 8];
        dib[0..4].copy_from_slice(&40u32.to_le_bytes());
        dib[4..8].copy_from_slice(&2i32.to_le_bytes());
        dib[8..12].copy_from_slice(&2i32.to_le_bytes());
        dib[12..14].copy_from_slice(&1u16.to_le_bytes());
        dib[14..16].copy_from_slice(&24u16.to_le_bytes());
        // hàng dưới (được lưu trước): đỏ (BGR 0,0,255), xanh lá
        dib[40..43].copy_from_slice(&[0, 0, 255]);
        dib[43..46].copy_from_slice(&[0, 255, 0]);
        // hàng trên: xanh dương, trắng
        dib[48..51].copy_from_slice(&[255, 0, 0]);
        dib[51..54].copy_from_slice(&[255, 255, 255]);
        let (w, h, px) = decode_dib_rgba(&dib).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(&px[0..4], &[0, 0, 255, 255], "trên-trái xanh dương");
        assert_eq!(&px[4..8], &[255, 255, 255, 255], "trên-phải trắng");
        assert_eq!(&px[8..12], &[255, 0, 0, 255], "dưới-trái đỏ");
        assert_eq!(&px[12..16], &[0, 255, 0, 255], "dưới-phải xanh lá");
        // DIB hỏng không panic
        assert!(decode_dib_rgba(&[0u8; 10]).is_err());
        assert!(decode_png_rgba(b"not png").is_err());
        // thu nhỏ ≤ 256 giữ tỉ lệ
        let big = vec![255u8; 512 * 100 * 4];
        let (nw, nh, out) = downscale_rgba(512, 100, &big, 256);
        assert_eq!((nw, nh), (256, 50));
        assert_eq!(out.len(), 256 * 50 * 4);
        let p = preview_png_from_rgba(512, 100, &big).unwrap();
        let (pw, ph, _) = decode_png_rgba(&p).unwrap();
        assert!(pw <= 256 && ph <= 256);
        assert_eq!((pw, ph), (256, 50));
        // kích thước lạ không panic
        assert!(preview_png_from_rgba(0, 10, &[]).is_err());
    }

    #[test]
    fn dib_header_40_bytes_and_roundtrip_sizes() {
        for (w, h) in [(1u32, 1u32), (2, 2), (3, 2), (5, 7), (17, 3)] {
            let rgba: Vec<u8> = (0..(w * h) as usize).flat_map(|i| [(i * 7) as u8, (i * 13) as u8, (i * 29) as u8, (i * 53) as u8]).collect();
            let dib = encode_dib_rgba(w, h, &rgba);
            assert_eq!(dib.len(), 40 + (w * h * 4) as usize);
            assert_eq!(u32::from_le_bytes(dib[0..4].try_into().unwrap()), 40, "biSize=40");
            assert_eq!(i32::from_le_bytes(dib[4..8].try_into().unwrap()) as u32, w);
            assert_eq!(i32::from_le_bytes(dib[8..12].try_into().unwrap()) as u32, h);
            assert_eq!(u32::from_le_bytes(dib[20..24].try_into().unwrap()) as usize, (w * h * 4) as usize, "biSizeImage");
            assert_eq!(&dib[24..40], &[0u8; 16], "4 trường PelsPerMeter/ClrUsed/ClrImportant = 0");
            let (dw, dh, back) = decode_dib_rgba(&dib).expect("DIB hợp lệ phải giải lại được");
            assert_eq!((dw, dh), (w, h));
            assert_eq!(back.len(), rgba.len());
            for (a, b) in rgba.chunks_exact(4).zip(back.chunks_exact(4)) {
                assert_eq!(&b[..3], &a[..3], "màu RGB giữ nguyên");
                assert_eq!(b[3], 255, "alpha DIB ghi 255");
            }
        }
    }

    #[test]
    fn prepare_payload_errors_before_clipboard_and_missing_preview_not_suppressed() {
        let dir = tmp_dir("payload");
        let mut bad = ClipEntry { id: "deadbeefdeadbeef".into(), kind: ClipKind::Image, text: String::new(), files: Vec::new(), image: "deadbeefdeadbeef.png".into(), pinned: false, time: 1 };
        assert!(matches!(prepare_clipboard_payload(&bad, &dir), Err(_)), "thiếu tệp phải lỗi trước khi mở clipboard");
        std::fs::write(dir.join(&bad.image), b"not a png").unwrap();
        assert!(matches!(prepare_clipboard_payload(&bad, &dir), Err(_)), "PNG hỏng phải lỗi");
        bad.image = "../evil.png".into();
        assert!(matches!(prepare_clipboard_payload(&bad, &dir), Err(_)), "tên tệp không an toàn bị từ chối");
        // entry ảnh thiếu file: write_entry trả Err, không đặt suppress và không giữ khoá clipboard
        let missing = ClipEntry { id: "0123456789abcdef".into(), kind: ClipKind::Image, text: String::new(), files: Vec::new(), image: "0123456789abcdef.png".into(), pinned: false, time: 2 };
        assert!(write_entry_to_clipboard(&missing).is_err());
        assert!(!take_suppress_matches(&missing.id), "lỗi chuẩn bị không để dấu ức chế");
        assert!(open_clipboard_retry().is_ok(), "clipboard phải đóng, mở lại được ngay");
        {
            let _guard = ClipboardGuard;
        }
        // payload văn bản UTF-16LE có NUL cuối
        let e = entry_from_text("Chào", 3).unwrap();
        match prepare_clipboard_payload(&e, &dir).unwrap() {
            ClipboardPayload::Text(bytes) => {
                assert_eq!(bytes.len(), ("Chào".encode_utf16().count() + 1) * 2);
                assert_eq!(&bytes[bytes.len() - 2..], &[0, 0]);
            }
            _ => panic!("phải là Text"),
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn dib_header_usable_detects_bitfields_and_preview_falls_back_to_bitmap() {
        let mut standard = vec![0u8; 44];
        standard[0..4].copy_from_slice(&40u32.to_le_bytes());
        standard[14..16].copy_from_slice(&32u16.to_le_bytes());
        assert!(dib_header_usable(&standard));
        let mut bitfields = standard.clone();
        bitfields[16..20].copy_from_slice(&3u32.to_le_bytes()); // BI_BITFIELDS (.NET Clipboard.SetImage)
        assert!(!dib_header_usable(&bitfields));
        let mut rgb24 = standard.clone();
        rgb24[14..16].copy_from_slice(&24u16.to_le_bytes());
        assert!(dib_header_usable(&rgb24));
        // ảnh từ CF_DIB bitfields + CF_BITMAP dự phòng vẫn tạo được preview
        let bitmap_rgba = vec![255u8, 0, 0, 255, 0, 255, 0, 255, 0, 0, 255, 255, 255, 255, 255, 255];
        let raw = RawClipboard::ImageCandidates { png: None, dib: Some(bitfields), bitmap: Some((2, 2, bitmap_rgba)) };
        let cap = preview_from_raw(raw).expect("fallback bitmap phải tạo preview");
        match cap {
            Captured::Image(png) => {
                let (w, h, _) = decode_png_rgba(&png).unwrap();
                assert_eq!((w, h), (2, 2));
            }
            _ => panic!("phải là Image"),
        }
    }

    #[test]
    fn capture_outcome_seq_updates_only_when_not_busy() {
        assert_eq!(advance_seq(10, 99, &ClipboardRead::Busy), 10, "Busy giữ last_seq để thử lại");
        assert_eq!(advance_seq(10, 99, &ClipboardRead::Skipped), 99, "bị loại trừ/rỗng vẫn tiến seq");
        assert_eq!(advance_seq(10, 42, &ClipboardRead::Captured(Captured::Text("x".into()))), 42);
    }

    #[test]
    fn parse_store_skips_invalid_duplicate_id_before_valid_one() {
        let raw = r#"{"entries":[
            {"id":"aa","kind":"text","text":"","time":1},
            {"id":"aa","kind":"text","text":"bản tốt","time":2},
            {"id":"bb","kind":"files","files":[],"time":3},
            {"id":"bb","kind":"files","files":["C:\\ok.txt"],"time":4}
        ]}"#;
        let s = parse_store(raw);
        assert_eq!(s.entries.len(), 2);
        assert!(s.entries.iter().any(|e| e.id == "aa" && e.text == "bản tốt"));
        assert!(s.entries.iter().any(|e| e.id == "bb" && e.files.len() == 1));
    }

    #[test]
    fn preview_budget_drops_missing_or_corrupt_image_entries() {
        let dir = tmp_dir("badpreview");
        let mut s = ClipStore::default();
        let good_png = preview_png_from_rgba(1, 1, &[1, 2, 3, 255]).unwrap();
        let good = entry_from_preview_png(&good_png, 10).unwrap();
        std::fs::write(dir.join(&good.image), &good_png).unwrap();
        let missing = ClipEntry { id: "aaaabbbbccccdddd".into(), kind: ClipKind::Image, text: String::new(), files: Vec::new(), image: "aaaabbbbccccdddd.png".into(), pinned: true, time: 11 };
        let corrupt = ClipEntry { id: "bbbbccccddddeeee".into(), kind: ClipKind::Image, text: String::new(), files: Vec::new(), image: "bbbbccccddddeeee.png".into(), pinned: false, time: 12 };
        std::fs::write(dir.join(&corrupt.image), b"khong phai png").unwrap();
        let zero = ClipEntry { id: "ccccddddeeeeffff".into(), kind: ClipKind::Image, text: String::new(), files: Vec::new(), image: "ccccddddeeeeffff.png".into(), pinned: false, time: 13 };
        std::fs::write(dir.join(&zero.image), b"").unwrap();
        s.upsert(good.clone());
        s.upsert(missing.clone());
        s.upsert(corrupt.clone());
        s.upsert(zero.clone());
        assert!(enforce_preview_budget(&mut s, &dir, 10, u64::MAX));
        assert_eq!(s.entries.len(), 1);
        assert!(s.find(&good.id).is_some());
        for bad in [&missing, &corrupt, &zero] {
            assert!(s.find(&bad.id).is_none(), "ảnh thiếu/hỏng bị loại kể cả đã ghim");
            assert!(!dir.join(&bad.image).exists(), "tệp hỏng bị dọn");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn write_preview_file_only_reports_success_after_verified_write() {
        let dir = tmp_dir("writeprev");
        let png = preview_png_from_rgba(2, 1, &[9, 8, 7, 255, 6, 5, 4, 255]).unwrap();
        let (e, created) = write_preview_file(&dir, &png, 5).unwrap();
        assert!(created && preview_file_size(&dir, &e.image).is_some());
        assert!(!dir.join(format!("{}.tmp", e.image)).exists());
        let (e2, created2) = write_preview_file(&dir, &png, 6).unwrap();
        assert_eq!(e2.id, e.id);
        assert!(!created2, "tệp hợp lệ sẵn có được dùng lại");
        // dữ liệu không phải PNG: return Err và không để lại tệp rác
        assert!(write_preview_file(&dir, b"khong-phai-png", 7).is_err());
        assert!(std::fs::read_dir(&dir).unwrap().flatten().all(|f| f.path().file_name().unwrap().to_string_lossy().ends_with(".tmp") == false));
        // thư mục đích là một tệp → lỗi, không panic
        let blocker = dir.join("blocker");
        std::fs::write(&blocker, b"x").unwrap();
        assert!(write_preview_file(&blocker, &png, 8).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn store_mutation_lock_serializes_read_modify_write() {
        let cell = Arc::new(Mutex::new(Some(ClipStore::default())));
        let mut hs = Vec::new();
        for i in 0..2u64 {
            let cell = cell.clone();
            hs.push(std::thread::spawn(move || {
                for n in 0..25u64 {
                    let _g = lock_store();
                    let mut s = cell.lock().unwrap_or_else(|e| e.into_inner()).take().expect("kho tạm bị mất khi đang giữ khoá");
                    std::thread::yield_now();
                    s.upsert(entry_from_text(&format!("th-{i}-{n}"), i * 100 + n).unwrap());
                    *cell.lock().unwrap_or_else(|e| e.into_inner()) = Some(s);
                }
            }));
        }
        for h in hs {
            h.join().unwrap();
        }
        let s = cell.lock().unwrap_or_else(|e| e.into_inner()).take().unwrap();
        assert_eq!(s.entries.len(), 50, "không mất cập nhật nào khi hai luồng cùng sửa kho");
    }
}
