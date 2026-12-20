//! Tìm tệp / thư mục theo tên trong các thư mục người dùng chọn (mặc định 6 thư mục cá nhân).
//! - Không quét cả ổ; từ chối gốc ổ và thư mục hệ thống; tối đa 12 gốc, 60 000 mục, độ sâu 24.
//! - Luồng nền đơn tuyến (single-flight): nạp cache trước cho tức thì, quét lại khi cache cũ > 5 phút
//!   hoặc khi bấm "Quét lại"; cache `%LOCALAPPDATA%\S.ynk\spot-files-index.json`, parse chịu lỗi.
//! - Bỏ qua mục ẩn/hệ thống/reparse point (junction/symlink), `.git`, `node_modules`, `target`, `AppData`,
//!   thư mục rác; lỗi quyền bị bỏ qua và đi tiếp. Tìm kiếm trong ảnh chụp bộ nhớ (Arc), không đụng đĩa.

use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, LazyLock, Mutex};

use super::matcher;
use super::prefs;

pub const MAX_ROOTS: usize = 12;
pub const MAX_ENTRIES: usize = 60_000;
pub const MAX_DEPTH: usize = 24;
pub const INDEX_VERSION: u32 = 1;
/// Cache còn hạn 5 phút thì chưa quét lại.
pub const CACHE_TTL_SECS: u64 = 300;
pub const MAX_SEARCH_HITS: usize = 5;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileEntry {
    pub name: String,
    pub path: String,
    pub dir: bool,
    pub size: u64,
}

// ---------------------------------------------------------------- thư mục gốc: mặc định / kiểm tra (thuần)

/// Sáu thư mục cá nhân mặc định dưới hồ sơ người dùng.
pub fn default_roots(userprofile: &Path) -> Vec<String> {
    ["Desktop", "Documents", "Downloads", "Pictures", "Videos", "Music"]
        .iter()
        .map(|d| userprofile.join(d).display().to_string())
        .collect()
}

fn is_drive_root(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

fn norm_slashes(raw: &str) -> String {
    let mut s = raw.trim().trim_matches('"').replace('/', "\\");
    while s.len() > 3 && s.ends_with('\\') {
        s.pop();
    }
    if s.len() >= 2 && s.as_bytes()[0].is_ascii_lowercase() && s.as_bytes()[1] == b':' {
        let up = (s.as_bytes()[0] - 32) as char;
        s.replace_range(..1, &up.to_string());
    }
    s
}

fn starts_with_dir_ci(path: &str, dir: &str) -> bool {
    let (p, d) = (path.to_lowercase(), dir.trim_end_matches(['\\', '/']).to_lowercase());
    if d.is_empty() {
        return false;
    }
    p == d || (p.starts_with(&d) && p.as_bytes().get(d.len()) == Some(&b'\\'))
}

/// Kiểm tra cú pháp + an toàn (không cần đĩa): đường dẫn tuyệt đối ổ cục bộ, không phải gốc ổ,
/// không chứa `..`/ký tự cấm, không nằm trong thư mục hệ thống. Trả đường dẫn đã chuẩn hoá.
pub fn validate_root_with(raw: &str, sys_dirs: &[String]) -> Result<String, String> {
    let s = norm_slashes(raw);
    if s.is_empty() {
        return Err("Thư mục trống".into());
    }
    if s.starts_with(r"\\") {
        return Err("Không hỗ trợ đường dẫn mạng (UNC)".into());
    }
    let b = s.as_bytes();
    let abs = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\';
    if !abs {
        return Err("Cần đường dẫn tuyệt đối (vd D:\\TaiLieu)".into());
    }
    if is_drive_root(&s) {
        return Err("Không quét cả ổ — chọn thư mục con cụ thể".into());
    }
    if s.chars().count() > 260 {
        return Err("Đường dẫn quá dài".into());
    }
    if s.chars().any(|c| c.is_control() || matches!(c, '<' | '>' | '"' | '|' | '?' | '*')) {
        return Err("Đường dẫn chứa ký tự không hợp lệ".into());
    }
    if s.split('\\').any(|seg| seg == "..") {
        return Err("Đường dẫn không được chứa ..".into());
    }
    // thư mục hệ thống / dữ liệu ứng dụng: từ chối dù người dùng gõ tay
    let low = s.to_lowercase();
    if let Some(rest) = low.get(3..) {
        let first = rest.split('\\').next().unwrap_or("");
        if matches!(first, "windows" | "program files" | "program files (x86)" | "programdata") {
            return Err("Không quét thư mục hệ thống".into());
        }
        if rest.split('\\').any(|seg| seg == "appdata" || seg == "$recycle.bin" || seg == "system volume information") {
            return Err("Không quét AppData / thư mục hệ thống".into());
        }
    }
    for d in sys_dirs {
        if starts_with_dir_ci(&s, d) {
            return Err("Không quét thư mục hệ thống".into());
        }
    }
    Ok(s)
}

/// Danh sách thư mục gốc từ chuỗi cài đặt (phân tách `;` hoặc xuống dòng). Trống → 6 mặc định.
/// Dòng sai bị bỏ qua; khử trùng; tối đa 12. `require_exists` kiểm tra thư mục có thật trên đĩa.
pub fn normalize_root_list(raw: &str, userprofile: &Path, sys_dirs: &[String], require_exists: bool) -> Vec<String> {
    let items: Vec<String> = if raw.trim().is_empty() {
        default_roots(userprofile)
    } else {
        raw.split([';', '\n', '\r']).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
    };
    let mut out: Vec<String> = Vec::new();
    for it in items {
        let Ok(p) = validate_root_with(&it, sys_dirs) else { continue };
        if require_exists && !Path::new(&p).is_dir() {
            continue;
        }
        if out.iter().any(|x| x.eq_ignore_ascii_case(&p)) {
            continue;
        }
        if out.len() >= MAX_ROOTS {
            break;
        }
        out.push(p);
    }
    out
}

pub fn system_dirs() -> Vec<String> {
    let mut v = Vec::new();
    for k in ["SystemRoot", "windir", "ProgramFiles", "ProgramFiles(x86)", "ProgramData", "LOCALAPPDATA", "APPDATA"] {
        if let Some(s) = std::env::var_os(k) {
            v.push(Path::new(&s).display().to_string());
        }
    }
    v
}

pub fn userprofile() -> std::path::PathBuf {
    std::env::var_os("USERPROFILE").map(std::path::PathBuf::from).unwrap_or_default()
}

/// Thư mục gốc đang dùng theo tuỳ chọn người dùng (đã kiểm tra tồn tại).
pub fn effective_roots(prefs: &prefs::UserPrefs) -> Vec<String> {
    normalize_root_list(&prefs.file_roots, &userprofile(), &system_dirs(), true)
}

// ---------------------------------------------------------------- quét (thuần đĩa, test bằng thư mục tạm)

/// Tên thư mục rác bỏ qua (không phân biệt hoa/thường/dấu).
pub fn should_skip_dir(name: &str) -> bool {
    let f: String = matcher::fold(name).into_iter().collect();
    matches!(
        f.as_str(),
        ".git" | "node_modules" | "target" | "appdata" | "$recycle.bin" | "recycle.bin" | "system volume information" | "temp" | "__pycache__" | ".cache"
    )
}

fn attrs_of(path: &Path) -> u32 {
    use windows::core::PCWSTR;
    use windows::Win32::Storage::FileSystem::{GetFileAttributesW, INVALID_FILE_ATTRIBUTES};
    let w = crate::util::wide(&path.display().to_string());
    let a = unsafe { GetFileAttributesW(PCWSTR(w.as_ptr())) };
    if a == INVALID_FILE_ATTRIBUTES {
        u32::MAX
    } else {
        a
    }
}

fn is_hidden_system_reparse(path: &Path) -> bool {
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_REPARSE_POINT, FILE_ATTRIBUTE_SYSTEM};
    let a = attrs_of(path);
    a == u32::MAX || (a & (FILE_ATTRIBUTE_HIDDEN.0 | FILE_ATTRIBUTE_SYSTEM.0 | FILE_ATTRIBUTE_REPARSE_POINT.0)) != 0
}

/// Duyệt các gốc (đã kiểm tra) có giới hạn số mục + độ sâu; bỏ qua ẩn/hệ thống/reparse/lỗi quyền.
pub fn scan_roots_capped(roots: &[String], max_entries: usize) -> Vec<FileEntry> {
    let mut out: Vec<FileEntry> = Vec::new();
    'roots: for root in roots {
        let rp = Path::new(root);
        if !rp.is_dir() {
            continue;
        }
        // (đường dẫn, độ sâu)
        let mut stack: Vec<(std::path::PathBuf, usize)> = vec![(rp.to_path_buf(), 0)];
        while let Some((dir, depth)) = stack.pop() {
            if depth >= MAX_DEPTH {
                continue;
            }
            let Ok(rd) = std::fs::read_dir(&dir) else { continue };
            for ent in rd.flatten() {
                let p = ent.path();
                let Some(name) = p.file_name().and_then(|n| n.to_str()).map(String::from) else { continue };
                if is_hidden_system_reparse(&p) {
                    continue;
                }
                let Ok(md) = std::fs::symlink_metadata(&p) else { continue };
                let is_dir = md.file_type().is_dir();
                if is_dir {
                    if should_skip_dir(&name) {
                        continue;
                    }
                    out.push(FileEntry { name, path: p.display().to_string(), dir: true, size: 0 });
                    if out.len() >= max_entries {
                        break 'roots;
                    }
                    stack.push((p, depth + 1));
                } else if md.file_type().is_file() {
                    out.push(FileEntry { name, path: p.display().to_string(), dir: false, size: md.len() });
                    if out.len() >= max_entries {
                        break 'roots;
                    }
                }
            }
        }
    }
    out.sort_by(|a, b| a.path.to_lowercase().cmp(&b.path.to_lowercase()).then_with(|| a.path.cmp(&b.path)));
    out
}

pub fn scan_roots(roots: &[String]) -> Vec<FileEntry> {
    scan_roots_capped(roots, MAX_ENTRIES)
}

// ---------------------------------------------------------------- so khớp / xếp hạng (thuần)

fn fold_string(s: &str) -> String {
    matcher::fold(s).into_iter().collect()
}

fn is_word_boundary(name_folded: &str, pos: usize) -> bool {
    pos == 0
        || name_folded[..pos].chars().next_back().is_some_and(|c| {
            c.is_whitespace() || matches!(c, '_' | '-' | '.' | '(' | ')' | '[' | ']' | '·' | '…' | '+' | ',')
        })
}

fn token_score(tok: &str, name: &str, stem: &str, ext: Option<&str>) -> Option<i32> {
    if tok.is_empty() {
        return Some(0);
    }
    if tok == name {
        return Some(10_000);
    }
    if tok == stem {
        return Some(9_000);
    }
    if name.starts_with(tok) {
        return Some(7_500 - (name.chars().count().saturating_sub(tok.chars().count()) as i32).min(400));
    }
    if stem.starts_with(tok) {
        return Some(6_800 - (stem.chars().count().saturating_sub(tok.chars().count()) as i32).min(400));
    }
    if ext == Some(tok) {
        return Some(3_800);
    }
    // đầu từ (sau dấu phân cách)
    if let Some(pos) = name.find(tok) {
        if is_word_boundary(name, pos) {
            return Some(5_500 - (pos as i32).min(300));
        }
    }
    if let Some(pos) = name.find(tok) {
        return Some(4_000 - (pos as i32).min(300));
    }
    if let Some(pos) = stem.find(tok) {
        return Some(3_000 - (pos as i32).min(200));
    }
    None
}

/// Điểm khớp tên tệp/thư mục: đúng cả tên > đúng phần tên (stem) > đầu tên > đầu stem >
/// đầu từ > đuôi (extension) > chuỗi con. Nhiều từ: ưu tiên cả cụm, nếu không thì mọi từ phải khớp.
pub fn score_name(query: &str, name: &str, _dir: bool) -> Option<i32> {
    let q = fold_string(query);
    let q = q.split_whitespace().collect::<Vec<_>>().join(" ");
    if q.is_empty() {
        return None;
    }
    let n = fold_string(name);
    if n.is_empty() {
        return None;
    }
    let (stem, ext) = match n.rsplit_once('.') {
        Some((s, e)) if !s.is_empty() => (s, Some(e)),
        _ => (n.as_str(), None),
    };
    if let Some(s) = token_score(&q, &n, stem, ext) {
        return Some(s);
    }
    let tokens: Vec<&str> = q.split(' ').collect();
    if tokens.len() > 1 {
        let mut min = i32::MAX;
        let mut all = true;
        for t in &tokens {
            match token_score(t, &n, stem, ext) {
                Some(s) => min = min.min(s),
                None => {
                    all = false;
                    break;
                }
            }
        }
        if all {
            return Some(min.saturating_sub(500).max(100));
        }
    }
    None
}

pub fn search_entries<'a>(entries: &'a [FileEntry], query: &str, limit: usize) -> Vec<&'a FileEntry> {
    let mut hits: Vec<(i32, &FileEntry)> = Vec::new();
    for e in entries {
        if let Some(s) = score_name(query, &e.name, e.dir) {
            hits.push((s, e));
        }
    }
    hits.sort_by(|a, b| {
        b.0.cmp(&a.0)
            .then_with(|| a.1.name.chars().count().cmp(&b.1.name.chars().count()))
            .then_with(|| a.1.name.to_lowercase().cmp(&b.1.name.to_lowercase()))
            .then_with(|| a.1.path.to_lowercase().cmp(&b.1.path.to_lowercase()))
    });
    hits.into_iter().take(limit).map(|(_, e)| e).collect()
}

/// Đường dẫn thư mục cha để hiện phụ đề (rỗng nếu không có).
pub fn parent_display(path: &str) -> String {
    Path::new(path).parent().map(|p| p.display().to_string()).unwrap_or_default()
}

/// Cắt giữa chuỗi dài (giữ đầu + cuối) cho phụ đề.
pub fn truncate_middle(s: &str, max_chars: usize) -> String {
    let chars: Vec<char> = s.chars().collect();
    if chars.len() <= max_chars || max_chars < 5 {
        return s.to_string();
    }
    let keep = max_chars - 1;
    let head = keep / 2;
    let tail = keep - head;
    let mut out: String = chars[..head].iter().collect();
    out.push('…');
    out.extend(chars[chars.len() - tail..].iter());
    out
}

// ---------------------------------------------------------------- cache (thuần + đĩa)

pub fn cache_file() -> std::path::PathBuf {
    std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_default().join("S.ynk").join("spot-files-index.json")
}

pub fn cache_to_json(saved_at: u64, entries: &[FileEntry]) -> String {
    let arr: Vec<serde_json::Value> = entries
        .iter()
        .take(MAX_ENTRIES)
        .map(|e| serde_json::json!({"name": e.name, "path": e.path, "dir": e.dir, "size": e.size}))
        .collect();
    serde_json::json!({"version": INDEX_VERSION, "saved_at": saved_at, "entries": arr}).to_string()
}

/// Parse cache chịu lỗi: JSON hỏng → `None`; từng mục sai bị bỏ; cắt theo MAX_ENTRIES.
pub fn parse_cache(raw: &str) -> Option<(u64, Vec<FileEntry>)> {
    let v = serde_json::from_str::<serde_json::Value>(raw.trim_start_matches('\u{feff}')).ok()?;
    let saved_at = v.get("saved_at").and_then(|x| x.as_u64()).unwrap_or(0);
    let arr = v.get("entries")?.as_array()?;
    let mut out: Vec<FileEntry> = Vec::new();
    for it in arr.iter().take(MAX_ENTRIES) {
        let Some(name) = it.get("name").and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()) else { continue };
        let Some(path) = it.get("path").and_then(|x| x.as_str()).map(str::trim).filter(|s| !s.is_empty()) else { continue };
        let dir = it.get("dir").and_then(|x| x.as_bool()).unwrap_or(false);
        let size = it.get("size").and_then(|x| x.as_u64()).unwrap_or(0);
        out.push(FileEntry { name: name.to_string(), path: path.to_string(), dir, size });
    }
    Some((saved_at, out))
}

pub fn load_cache_from(path: &Path) -> Option<(u64, Vec<FileEntry>)> {
    let raw = std::fs::read_to_string(path).ok()?;
    parse_cache(&raw)
}

pub fn save_cache_to(path: &Path, saved_at: u64, entries: &[FileEntry]) {
    if let Err(e) = prefs::write_atomic(path, &cache_to_json(saved_at, entries)) {
        crate::settings::perf("spot.log", &format!("luu spot-files-index.json loi: {e}"));
    }
}

// ---------------------------------------------------------------- trạng thái nền

static SNAP: LazyLock<Mutex<Arc<Vec<FileEntry>>>> = LazyLock::new(|| Mutex::new(Arc::new(Vec::new())));
static LOADED: AtomicBool = AtomicBool::new(false);
static SCANNING: AtomicBool = AtomicBool::new(false);
/// có yêu cầu quét lại (force) đến trong lúc một lần quét đang chạy
static PENDING_SCAN: AtomicBool = AtomicBool::new(false);
static LAST_SCAN: AtomicU64 = AtomicU64::new(0);
static GEN: AtomicU64 = AtomicU64::new(0);

pub fn snapshot() -> Arc<Vec<FileEntry>> {
    SNAP.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

/// (bật, số mục đã có trong bộ nhớ, đang quét, lần quét/cache cuối giây Unix)
pub fn status() -> (bool, usize, bool, u64) {
    let enabled = prefs::load_prefs().files_enabled;
    let count = SNAP.lock().unwrap_or_else(|e| e.into_inner()).len();
    (enabled, count, SCANNING.load(Ordering::SeqCst), LAST_SCAN.load(Ordering::SeqCst))
}

/// Gọi khi mở app / mở Spotlight: nạp cache hoặc quét lại ở luồng nền nếu cần (không trùng lần quét).
pub fn refresh_if_stale() {
    spawn_worker(false);
}

/// Buộc quét lại (nút "Quét lại" trong Cài đặt).
pub fn rescan() {
    spawn_worker(true);
}

/// Tắt / đổi danh sách gốc: xoá cache + ảnh chụp, huỷ kết quả lần quét đang chạy.
pub fn clear_cache() {
    PENDING_SCAN.store(false, Ordering::SeqCst);
    GEN.fetch_add(1, Ordering::SeqCst);
    *SNAP.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(Vec::new());
    LOADED.store(true, Ordering::SeqCst);
    LAST_SCAN.store(0, Ordering::SeqCst);
    let _ = std::fs::remove_file(cache_file());
}

fn finish_scan() {
    SCANNING.store(false, Ordering::SeqCst);
    if PENDING_SCAN.swap(false, Ordering::SeqCst) {
        spawn_worker(true);
    }
}

fn spawn_worker(force: bool) {
    if SCANNING.compare_exchange(false, true, Ordering::SeqCst, Ordering::SeqCst).is_err() {
        if force {
            PENDING_SCAN.store(true, Ordering::SeqCst);
        }
        return;
    }
    let _ = std::thread::Builder::new().name("synk-files".into()).spawn(move || {
        let gen = GEN.load(Ordering::SeqCst);
        let p = prefs::load_prefs();
        if !p.files_enabled {
            finish_scan();
            return;
        }
        // 1. nạp cache cũ (nếu chưa nạp) để tìm được ngay
        if !LOADED.load(Ordering::SeqCst) {
            if let Some((saved, entries)) = load_cache_from(&cache_file()) {
                if GEN.load(Ordering::SeqCst) == gen {
                    *SNAP.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(entries);
                    LAST_SCAN.store(saved, Ordering::SeqCst);
                }
            }
            LOADED.store(true, Ordering::SeqCst);
        }
        let now = prefs::now_secs();
        let last = LAST_SCAN.load(Ordering::SeqCst);
        if !force && last > 0 && now.saturating_sub(last) < CACHE_TTL_SECS {
            finish_scan();
            return;
        }
        // 2. quét lại
        let roots = effective_roots(&p);
        let entries = scan_roots(&roots);
        if GEN.load(Ordering::SeqCst) != gen || !prefs::load_prefs().files_enabled {
            finish_scan();
            return;
        }
        let now = prefs::now_secs();
        save_cache_to(&cache_file(), now, &entries);
        *SNAP.lock().unwrap_or_else(|e| e.into_inner()) = Arc::new(entries);
        LAST_SCAN.store(now, Ordering::SeqCst);
        finish_scan();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp_dir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("synk-files-test-{tag}-{}-{}", std::process::id(), prefs::now_secs()));
        let _ = std::fs::create_dir_all(&d);
        d
    }

    #[test]
    fn root_validation_rejects_drives_system_and_relative() {
        let sys = vec![r"C:\Windows".to_string(), r"C:\Program Files".to_string(), r"C:\Users\me\AppData".to_string()];
        assert_eq!(validate_root_with(r"D:\TaiLieu", &sys).unwrap(), r"D:\TaiLieu");
        assert_eq!(validate_root_with("  \"D:/Tai Lieu/\" ", &sys).unwrap(), r"D:\Tai Lieu");
        for bad in ["", r"C:\", "D:/", r"tai lieu", r"\\server\share", r"D:\a\..\b", r"C:\Windows\System32", r"C:\Program Files\App", r"C:\Users\me\AppData\Roaming", r"D:\x\AppData\y", r"C:\a\b*c"] {
            assert!(validate_root_with(bad, &sys).is_err(), "phải từ chối: {bad:?}");
        }
        // không chặn nhầm thư mục tên giống phần đầu
        assert!(validate_root_with(r"D:\WindowsBackup", &sys).is_ok());
        // không cần tồn tại khi chỉ kiểm tra cú pháp
    }

    #[test]
    fn root_list_default_split_dedupe_cap_and_exists() {
        let home = Path::new(r"C:\Users\me");
        let def = normalize_root_list("", home, &[], false);
        assert_eq!(def.len(), 6);
        assert!(def[0].ends_with(r"\Desktop"));
        let raw = r"D:\A; D:\A; e:\B\ ; ; nope; C:\; C:\Windows";
        let got = normalize_root_list(raw, home, &[r"C:\Windows".into()], false);
        assert_eq!(got, vec![r"D:\A".to_string(), r"E:\B".to_string()]);
        // tối đa 12
        let many: String = (0..20).map(|i| format!("D:\\R{i}")).collect::<Vec<_>>().join(";");
        assert_eq!(normalize_root_list(&many, home, &[], false).len(), MAX_ROOTS);
        // kiểm tra tồn tại: dùng thư mục hiện tại (không nằm trong AppData) + một thư mục chắc chắn không có
        let existing = std::env::current_dir().unwrap();
        let missing = existing.join(format!("__synk_khong_ton_tai_{}", std::process::id()));
        let raw = format!("{}\n{}", existing.display(), missing.display());
        let got = normalize_root_list(&raw, home, &[], true);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].to_lowercase(), existing.display().to_string().to_lowercase());
    }

    #[test]
    fn skip_rules_and_scan_caps_with_temp_dir() {
        for s in [".git", "node_modules", "target", "AppData", "TEMP", "$RECYCLE.BIN", "System Volume Information", "NODE_MODULES"] {
            assert!(should_skip_dir(s), "{s} phải bị bỏ qua");
        }
        assert!(!should_skip_dir("Documents"));
        assert!(!should_skip_dir("targets"));
        let d = tmp_dir("scan");
        let _ = std::fs::create_dir_all(d.join("sub").join("deeper"));
        let _ = std::fs::create_dir_all(d.join(".git"));
        let _ = std::fs::create_dir_all(d.join("node_modules").join("pkg"));
        let _ = std::fs::write(d.join("bao-cao.docx"), b"x").unwrap();
        let _ = std::fs::write(d.join("sub").join("deeper").join("note.txt"), b"abc").unwrap();
        let _ = std::fs::write(d.join(".git").join("config"), b"x").unwrap();
        let _ = std::fs::write(d.join("node_modules").join("pkg").join("a.js"), b"x").unwrap();
        let roots = vec![d.display().to_string(), d.join("khong-ton-tai").display().to_string()];
        let e = scan_roots_capped(&roots, 1000);
        let names: Vec<&str> = e.iter().map(|x| x.name.as_str()).collect();
        assert!(names.contains(&"bao-cao.docx"));
        assert!(names.contains(&"note.txt"));
        assert!(names.contains(&"sub"));
        assert!(!names.contains(&".git"));
        assert!(!names.contains(&"node_modules"));
        assert!(!names.contains(&"config"));
        assert!(!names.contains(&"a.js"));
        assert!(e.iter().find(|x| x.name == "bao-cao.docx").is_some_and(|x| !x.dir && x.size == 1));
        // chạm trần
        let capped = scan_roots_capped(&roots, 2);
        assert_eq!(capped.len(), 2);
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn scoring_exact_prefix_word_substring_extension_and_fold() {
        let s = |q: &str, n: &str| score_name(q, n, false);
        assert_eq!(s("report", "report"), Some(10_000));
        assert_eq!(s("report", "report.pdf"), Some(9_000), "đúng stem");
        let pre = s("rep", "report.pdf").unwrap();
        let word = s("port", "my-port-file.txt").unwrap();
        let sub = s("port", "report.pdf").unwrap();
        assert!(pre > word && word > sub, "{pre} > {word} > {sub}");
        assert_eq!(s("pdf", "report.pdf"), Some(3_800), "khớp đuôi");
        assert!(s("bao cao", "Báo cáo cuối năm.docx").is_some());
        assert!(s("bao cao", "Báo cáo.docx").unwrap() > s("bao cao", "bao-cao-2020.docx").unwrap());
        assert!(s("khong co", "Báo cáo.docx").is_none());
        // bỏ dấu cả hai phía
        assert_eq!(s("bao cao", "Báo Cáo.docx"), Some(9_000));
        // nhiều từ: mọi từ phải khớp
        assert!(s("bao nam", "bao-cao-nam.docx").is_some());
        assert!(s("bao xyz", "bao-cao-nam.docx").is_none());
        assert!(s("", "a.txt").is_none());
    }

    #[test]
    fn search_orders_and_limits_folders_too() {
        let mk = |name: &str, path: &str, dir: bool| FileEntry { name: name.into(), path: path.into(), dir, size: 0 };
        let entries = vec![
            mk("Báo cáo cuối năm.docx", r"C:\D\Báo cáo cuối năm.docx", false),
            mk("bao-cao.pdf", r"C:\D\bao-cao.pdf", false),
            mk("baocao", r"C:\D\baocao", true),
            mk("khac.txt", r"C:\D\khac.txt", false),
        ];
        let r = search_entries(&entries, "bao cao", 5);
        assert_eq!(r.len(), 3);
        assert_eq!(r[0].name, "Báo cáo cuối năm.docx", "khớp đầu phần tên (stem) đứng đầu");
        assert!(r.iter().all(|e| e.name != "khac.txt"));
        let r = search_entries(&entries, "baocao", 5);
        assert_eq!(r[0].name, "baocao", "khớp đúng cả tên đứng đầu");
        assert!(search_entries(&entries, "bao cao", 2).len() == 2);
        let r = search_entries(&entries, "BAO-CAO", 5);
        assert!(r.iter().any(|e| e.name == "bao-cao.pdf"));
        assert_eq!(parent_display(r"D:\A\b.txt"), r"D:\A");
        assert_eq!(truncate_middle(r"C:\Users\me\Documents\file.txt", 12).chars().count(), 12);
    }

    #[test]
    fn cache_lenient_roundtrip_and_atomic() {
        let d = tmp_dir("cache");
        let p = d.join("spot-files-index.json");
        let entries = vec![
            FileEntry { name: "a.txt".into(), path: r"C:\a.txt".into(), dir: false, size: 3 },
            FileEntry { name: "Sub".into(), path: r"C:\Sub".into(), dir: true, size: 0 },
        ];
        save_cache_to(&p, 1234, &entries);
        let (t, back) = load_cache_from(&p).unwrap();
        assert_eq!(t, 1234);
        assert_eq!(back, entries);
        assert!(!d.join("spot-files-index.json.tmp").exists());
        assert!(parse_cache("hỏng").is_none());
        assert!(parse_cache("{}").is_none());
        let bad = r#"{"saved_at":5,"entries":[{"name":"ok","path":"C:\\ok","dir":false,"size":1},{"name":"","path":"C:\\x"},{"path":"C:\\y"},null]}"#;
        let (t, e) = parse_cache(bad).unwrap();
        assert_eq!(t, 5);
        assert_eq!(e.len(), 1);
        let _ = std::fs::remove_dir_all(&d);
    }
}
