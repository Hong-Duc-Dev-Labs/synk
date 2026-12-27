//! Dọn dẹp sâu (GĐ 8, kế hoạch docs\ke-hoach-mo-rong.md mục 4). Luôn: quét → hiện dung lượng → người dùng tick → mới xoá.
//! - Cache / file tạm: xoá hẳn nội dung bên trong (giữ thư mục gốc), file đang mở thì bỏ qua.
//! - File lớn / trùng: CHỈ liệt kê; người dùng tự bấm "vào Thùng rác" từng file.
//! - Mục cần admin: chạy lại chính S.ynk.exe với quyền admin (hộp UAC) cho đúng lượt dọn đó (`--clean-admin`).
//! - Mỗi lượt dọn ghi nhật ký CSV: %LOCALAPPDATA%\S.ynk\logs\don-dep_YYYY-MM-DD.csv

use std::collections::HashMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System};
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{SHEmptyRecycleBinW, SHQueryRecycleBinW, SHQUERYRBINFO};

use crate::util::wide;

fn env(k: &str) -> PathBuf {
    PathBuf::from(std::env::var_os(k).unwrap_or_default())
}
fn win_dir() -> PathBuf {
    std::env::var_os("SystemRoot").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(r"C:\Windows"))
}

/* ------------------------------ đo dung lượng / xoá ------------------------------ */

/// tổng dung lượng + số file trong thư mục (bỏ qua liên kết/junction để không đi vòng). `min_age`: chỉ tính file cũ hơn.
fn dir_size(p: &Path, min_age: Option<Duration>) -> (u64, u64) {
    let mut stack = vec![p.to_path_buf()];
    let (mut bytes, mut files) = (0u64, 0u64);
    let now = SystemTime::now();
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            if ft.is_symlink() {
                continue;
            }
            if ft.is_dir() {
                stack.push(e.path());
            } else if let Ok(m) = e.metadata() {
                if let Some(age) = min_age {
                    let old = m.modified().ok().and_then(|t| now.duration_since(t).ok()).map(|a| a >= age).unwrap_or(true);
                    if !old {
                        continue;
                    }
                }
                bytes += m.len();
                files += 1;
            }
        }
    }
    (bytes, files)
}

pub struct Logger {
    f: Option<std::fs::File>,
}
impl Logger {
    pub fn open(path: &Path) -> Self {
        let _ = std::fs::create_dir_all(path.parent().unwrap_or(Path::new(".")));
        let new = !path.exists();
        let mut f = std::fs::OpenOptions::new().create(true).append(true).open(path).ok();
        if new {
            if let Some(f) = f.as_mut() {
                let _ = f.write_all("\u{feff}thoi_gian,muc,duong_dan,byte,ket_qua\r\n".as_bytes());
            }
        }
        Logger { f }
    }
    fn line(&mut self, cat: &str, p: &Path, bytes: u64, res: &str) {
        if let Some(f) = self.f.as_mut() {
            let t = chrono_now();
            let _ = write!(f, "{t},{cat},\"{}\",{bytes},{res}\r\n", p.display().to_string().replace('"', "'"));
        }
    }
}

/// Ghi một dòng vào nhật ký dọn dẹp (tab Dung lượng dùng chung sổ này).
pub(crate) fn note(cat: &str, p: &Path, bytes: u64, res: &str) {
    Logger::open(&log_path()).line(cat, p, bytes, res);
}

/// thời gian địa phương dạng 2026-12-07 15:04:05 (không cần thư viện ngày giờ)
pub fn chrono_now() -> String {
    use windows::Win32::System::SystemInformation::GetLocalTime;
    let t = unsafe { GetLocalTime() };
    format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond)
}
pub fn today() -> String {
    chrono_now()[..10].to_string()
}
pub fn log_path() -> PathBuf {
    env("LOCALAPPDATA").join("S.ynk").join("logs").join(format!("don-dep_{}.csv", today()))
}

/// xoá nội dung bên trong `root` (giữ chính `root`). Trả về (byte đã xoá, số file đã xoá, số file bỏ qua).
fn wipe(root: &Path, min_age: Option<Duration>, cat: &str, log: &mut Logger) -> (u64, u64, u64) {
    let (mut freed, mut n, mut skipped) = (0u64, 0u64, 0u64);
    let now = SystemTime::now();
    let mut dirs = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(rd) = std::fs::read_dir(&d) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let p = e.path();
            if ft.is_symlink() {
                continue; // không đi theo / không xoá liên kết
            }
            if ft.is_dir() {
                stack.push(p.clone());
                dirs.push(p);
                continue;
            }
            let Ok(m) = e.metadata() else { continue };
            if let Some(age) = min_age {
                if !m.modified().ok().and_then(|t| now.duration_since(t).ok()).map(|a| a >= age).unwrap_or(true) {
                    continue;
                }
            }
            let len = m.len();
            match std::fs::remove_file(&p) {
                Ok(()) => {
                    freed += len;
                    n += 1;
                    log.line(cat, &p, len, "da_xoa");
                }
                Err(_) => {
                    skipped += 1;
                    log.line(cat, &p, len, "bo_qua_dang_mo");
                }
            }
        }
    }
    // thư mục con rỗng: xoá từ sâu nhất lên (thư mục còn file thì remove_dir tự thất bại → giữ)
    dirs.sort_by_key(|d| std::cmp::Reverse(d.components().count()));
    for d in dirs {
        let _ = std::fs::remove_dir(d);
    }
    (freed, n, skipped)
}

/* ------------------------------ các mục ------------------------------ */

#[derive(Serialize, Clone, Default)]
pub struct Cat {
    pub id: String,
    pub name: String,
    pub desc: String,
    pub bytes: u64,
    pub files: u64,
    pub admin: bool,
    /// không dọn được lúc này (vd "Premiere đang mở")
    pub blocked: String,
    /// chỉ liệt kê (file lớn / trùng) — không có nút dọn
    pub list: bool,
    /// đề xuất tick sẵn
    pub on: bool,
    pub items: Vec<Item>,
}

#[derive(Serialize, Clone)]
pub struct Item {
    pub path: String,
    pub bytes: u64,
    /// nhóm file trùng (cùng số = cùng nội dung)
    pub group: u32,
}

struct Def {
    id: &'static str,
    name: &'static str,
    admin: bool,
    on: bool,
    min_age: Option<Duration>,
    /// ứng dụng phải đóng trước khi dọn (tên tiến trình, chữ thường)
    apps: &'static [(&'static str, &'static str)],
}

const DAY: Duration = Duration::from_secs(86_400);

const ADOBE: &[(&str, &str)] = &[
    ("adobe premiere pro.exe", "Premiere Pro"),
    ("afterfx.exe", "After Effects"),
    ("adobe media encoder.exe", "Media Encoder"),
    ("audition.exe", "Audition"),
];
const BROWSERS: &[(&str, &str)] = &[("chrome.exe", "Chrome"), ("msedge.exe", "Edge"), ("browser.exe", "Cốc Cốc")];

fn defs() -> Vec<Def> {
    vec![
        Def { id: "adobe", name: "Cache Adobe (Premiere · After Effects · Media Encoder)", admin: false, on: true, min_age: None, apps: ADOBE },
        Def { id: "temp", name: "File tạm của bạn (%TEMP%)", admin: false, on: true, min_age: Some(DAY), apps: &[] },
        Def { id: "wintemp", name: "File tạm Windows", admin: true, on: true, min_age: Some(DAY), apps: &[] },
        Def { id: "wu", name: "Cache Windows Update", admin: true, on: true, min_age: None, apps: &[] },
        Def { id: "do", name: "Delivery Optimization", admin: true, on: false, min_age: None, apps: &[] },
        Def { id: "recycle", name: "Thùng rác", admin: false, on: false, min_age: None, apps: &[] },
        Def { id: "logs", name: "Báo lỗi + file dump + ảnh thu nhỏ", admin: false, on: true, min_age: None, apps: &[] },
        Def { id: "browser", name: "Cache trình duyệt (Chrome · Edge · Cốc Cốc)", admin: false, on: true, min_age: None, apps: BROWSERS },
    ]
}

/// thư mục thuộc từng mục
fn paths(id: &str) -> Vec<PathBuf> {
    let app = env("APPDATA");
    let local = env("LOCALAPPDATA");
    let win = win_dir();
    match id {
        "adobe" => {
            let c = app.join("Adobe").join("Common");
            vec![c.join("Media Cache Files"), c.join("Media Cache"), c.join("Peak Files"), c.join("Team Projects Cache")]
        }
        "temp" => vec![std::env::temp_dir()],
        "wintemp" => vec![win.join("Temp")],
        "wu" => vec![win.join("SoftwareDistribution").join("Download")],
        "do" => vec![win.join(r"ServiceProfiles\NetworkService\AppData\Local\Microsoft\Windows\DeliveryOptimization\Cache")],
        "logs" => vec![
            local.join("CrashDumps"),
            local.join(r"Microsoft\Windows\WER\ReportArchive"),
            local.join(r"Microsoft\Windows\WER\ReportQueue"),
        ], // + thumbcache_*.db (thumbcache_files, xử lý riêng vì nằm chung thư mục với file khác)
        "browser" => browser_cache_dirs(),
        _ => vec![],
    }
}

/// Cache / Code Cache / GPUCache của mọi hồ sơ Chrome · Edge · Cốc Cốc (không đụng mật khẩu, lịch sử, cookie)
fn browser_cache_dirs() -> Vec<PathBuf> {
    let local = env("LOCALAPPDATA");
    let roots = [local.join(r"Google\Chrome\User Data"), local.join(r"Microsoft\Edge\User Data"), local.join(r"CocCoc\Browser\User Data")];
    let mut out = Vec::new();
    for r in roots {
        let Ok(rd) = std::fs::read_dir(&r) else { continue };
        for e in rd.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n == "Default" || n.starts_with("Profile ") || n == "Guest Profile" {
                for sub in ["Cache", "Code Cache", "GPUCache"] {
                    let p = e.path().join(sub);
                    if p.exists() {
                        out.push(p);
                    }
                }
            }
        }
        for sub in ["ShaderCache", "GrShaderCache", "GraphiteDawnCache"] {
            let p = r.join(sub);
            if p.exists() {
                out.push(p);
            }
        }
    }
    out
}

/// file thumbcache_*.db của Explorer (đang mở thì xoá không được → bỏ qua)
fn thumbcache_files() -> Vec<PathBuf> {
    let d = env("LOCALAPPDATA").join(r"Microsoft\Windows\Explorer");
    std::fs::read_dir(d)
        .map(|rd| {
            rd.flatten()
                .map(|e| e.path())
                .filter(|p| p.file_name().map(|n| n.to_string_lossy().starts_with("thumbcache_")).unwrap_or(false))
                .collect()
        })
        .unwrap_or_default()
}

/// app nào trong danh sách đang chạy (trả về tên hiển thị)
fn running(sys: &System, apps: &'static [(&'static str, &'static str)]) -> Vec<&'static str> {
    let names: Vec<String> = sys.processes().values().map(|p| p.name().to_string_lossy().to_lowercase()).collect();
    apps.iter().filter(|(exe, _)| names.iter().any(|n| n == exe)).map(|(_, label)| *label).collect()
}

/// Gốc ổ hệ thống ("C:\\") — chỉ đụng thùng rác của ổ này, không đụng thùng rác ổ USB / ổ khác.
fn sys_root() -> Vec<u16> {
    wide(&format!("{}\\", std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into())))
}

fn recycle_info() -> (u64, u64) {
    let root = sys_root();
    let mut q = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe {
        if SHQueryRecycleBinW(PCWSTR(root.as_ptr()), &mut q).is_ok() {
            return (q.i64Size.max(0) as u64, q.i64NumItems.max(0) as u64);
        }
    }
    (0, 0)
}

fn proc_sys() -> System {
    let mut sys = System::new();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing());
    sys
}

/// Quét mọi mục (không xoá gì). Có thể mất vài giây (file lớn / trùng).
pub fn scan() -> Vec<Cat> {
    let sys = proc_sys();
    let mut out = Vec::new();
    for d in defs() {
        let mut c = Cat { id: d.id.into(), name: d.name.into(), admin: d.admin, on: d.on, ..Default::default() };
        if d.id == "recycle" {
            let (b, n) = recycle_info();
            c.bytes = b;
            c.files = n;
            c.desc = format!("{n} mục trên ổ hệ thống · xoá hẳn, không lấy lại được");
        } else {
            let ps = paths(d.id);
            for p in &ps {
                let (b, n) = dir_size(p, d.min_age);
                c.bytes += b;
                c.files += n;
            }
            if d.id == "logs" {
                for f in thumbcache_files() {
                    if let Ok(m) = std::fs::metadata(&f) {
                        c.bytes += m.len();
                        c.files += 1;
                    }
                }
            }
            c.desc = match d.id {
                "adobe" => r"Media Cache + Peak Files · %APPDATA%\Adobe\Common".into(),
                "temp" => "file cũ hơn 1 ngày · file đang mở được bỏ qua".into(),
                "wintemp" => r"C:\Windows\Temp · file cũ hơn 1 ngày · cần quyền admin".into(),
                "wu" => "file cập nhật đã tải · cần quyền admin".into(),
                "do" => "bản cập nhật chia sẻ qua mạng · cần quyền admin".into(),
                "logs" => "báo lỗi WER, file dump, cache ảnh thu nhỏ của Explorer".into(),
                "browser" => format!("{} thư mục cache · không đụng mật khẩu, lịch sử, cookie", ps.len()),
                _ => String::new(),
            };
            if d.admin && c.bytes == 0 {
                c.desc.push_str(" · chưa đo được (cần admin)");
            }
        }
        let busy = running(&sys, d.apps);
        if !busy.is_empty() {
            c.blocked = format!("đóng {} trước khi dọn", busy.join(", "));
            c.on = false;
        }
        if c.bytes == 0 && c.files == 0 && !d.admin {
            c.on = false;
        }
        out.push(c);
    }
    let (large, dups) = large_and_dups();
    out.push(large);
    out.push(dups);
    out
}

/* ------------------------------ file lớn / trùng (chỉ liệt kê) ------------------------------ */

fn user_dirs() -> Vec<PathBuf> {
    let home = env("USERPROFILE");
    ["Desktop", "Downloads", "Documents", "Videos", "Pictures", "Music"].iter().map(|d| home.join(d)).collect()
}

fn hash_file(p: &Path, limit: Option<u64>) -> Option<u64> {
    use std::hash::Hasher;
    let mut f = std::fs::File::open(p).ok()?;
    let mut h = std::collections::hash_map::DefaultHasher::new();
    let mut buf = vec![0u8; 1 << 20];
    let mut left = limit.unwrap_or(u64::MAX);
    while left > 0 {
        let want = left.min(buf.len() as u64) as usize;
        let n = f.read(&mut buf[..want]).ok()?;
        if n == 0 {
            break;
        }
        h.write(&buf[..n]);
        left -= n as u64;
    }
    Some(h.finish())
}

fn large_and_dups() -> (Cat, Cat) {
    const LARGE: u64 = 1 << 30; // > 1 GB
    const DUP_MIN: u64 = 10 << 20; // xét trùng với file ≥ 10 MB
    let mut all: Vec<(PathBuf, u64)> = Vec::new();
    for root in user_dirs() {
        let mut stack = vec![root];
        while let Some(d) = stack.pop() {
            let Ok(rd) = std::fs::read_dir(&d) else { continue };
            for e in rd.flatten() {
                let Ok(ft) = e.file_type() else { continue };
                if ft.is_symlink() {
                    continue;
                }
                if ft.is_dir() {
                    stack.push(e.path());
                } else if let Ok(m) = e.metadata() {
                    if m.len() >= DUP_MIN {
                        all.push((e.path(), m.len()));
                    }
                }
            }
        }
    }
    let mut large: Vec<Item> = all.iter().filter(|(_, s)| *s >= LARGE).map(|(p, s)| Item { path: p.display().to_string(), bytes: *s, group: 0 }).collect();
    large.sort_by(|a, b| b.bytes.cmp(&a.bytes));
    let lb: u64 = large.iter().map(|i| i.bytes).sum();

    // trùng: cùng cỡ → cùng 1 MB đầu → cùng toàn bộ nội dung
    let mut by_size: HashMap<u64, Vec<&PathBuf>> = HashMap::new();
    for (p, s) in &all {
        by_size.entry(*s).or_default().push(p);
    }
    let mut groups: Vec<(u64, Vec<String>)> = Vec::new();
    for (size, ps) in by_size.into_iter().filter(|(_, v)| v.len() > 1) {
        let mut by_head: HashMap<u64, Vec<&PathBuf>> = HashMap::new();
        for p in ps {
            if let Some(h) = hash_file(p, Some(1 << 20)) {
                by_head.entry(h).or_default().push(p);
            }
        }
        for (_, ps) in by_head.into_iter().filter(|(_, v)| v.len() > 1) {
            let mut by_full: HashMap<u64, Vec<String>> = HashMap::new();
            for p in ps {
                if let Some(h) = hash_file(p, None) {
                    by_full.entry(h).or_default().push(p.display().to_string());
                }
            }
            for (_, v) in by_full.into_iter().filter(|(_, v)| v.len() > 1) {
                groups.push((size, v));
            }
        }
    }
    groups.sort_by(|a, b| (b.0 * (b.1.len() as u64 - 1)).cmp(&(a.0 * (a.1.len() as u64 - 1))));
    let mut dup_items = Vec::new();
    let mut waste = 0u64;
    for (gi, (size, v)) in groups.iter().enumerate() {
        waste += size * (v.len() as u64 - 1);
        for p in v {
            dup_items.push(Item { path: p.clone(), bytes: *size, group: gi as u32 + 1 });
        }
    }
    (
        Cat {
            id: "large".into(),
            name: "File lớn (> 1 GB)".into(),
            desc: format!("{} file trong Desktop, Downloads, Documents, Videos, Pictures, Music · chỉ liệt kê", large.len()),
            bytes: lb,
            files: large.len() as u64,
            list: true,
            items: large,
            ..Default::default()
        },
        Cat {
            id: "dups".into(),
            name: "File trùng nội dung (≥ 10 MB)".into(),
            desc: format!("{} nhóm · dung lượng thừa tính từ bản thứ 2 · chỉ liệt kê", groups.len()),
            bytes: waste,
            files: dup_items.len() as u64,
            list: true,
            items: dup_items,
            ..Default::default()
        },
    )
}

/* ------------------------------ dọn ------------------------------ */

#[derive(Serialize, Deserialize, Default, Clone)]
pub struct CleanResult {
    pub freed: u64,
    pub files: u64,
    pub skipped: u64,
    pub log: String,
    /// lỗi / ghi chú (vd "đã huỷ hộp UAC")
    pub notes: Vec<String>,
    /// mục đã dọn thật (bỏ qua vì app đang mở / huỷ UAC thì không có ở đây)
    #[serde(default)]
    pub done: Vec<String>,
}

/// dọn các mục KHÔNG cần admin (hoặc tất cả, nếu đang chạy với quyền admin)
pub fn clean_ids(ids: &[String], log_file: &Path) -> CleanResult {
    let mut log = Logger::open(log_file);
    let mut r = CleanResult { log: log_file.display().to_string(), ..Default::default() };
    let sys = proc_sys();
    for d in defs().into_iter().filter(|d| ids.iter().any(|i| i == d.id)) {
        let busy = running(&sys, d.apps);
        if !busy.is_empty() {
            r.notes.push(format!("{}: bỏ qua vì {} đang mở", d.name, busy.join(", ")));
            continue;
        }
        if d.id == "recycle" {
            let (b, n) = recycle_info();
            let flags = 0x1 | 0x2 | 0x4; // SHERB_NOCONFIRMATION | NOPROGRESSUI | NOSOUND
            let root = sys_root();
            if n == 0 {
                r.done.push(d.id.into()); // đã trống sẵn (Windows trả lỗi khi làm trống thùng rác rỗng)
            } else if let Err(e) = unsafe { SHEmptyRecycleBinW(None, PCWSTR(root.as_ptr()), flags) } {
                r.notes.push(format!("{}: chưa làm trống được ({})", d.name, e.message()));
            } else {
                r.done.push(d.id.into());
                r.freed += b;
                r.files += n;
                log.line(d.id, Path::new("Thùng rác"), b, "da_lam_trong");
            }
            continue;
        }
        for p in paths(d.id) {
            let (f, n, s) = wipe(&p, d.min_age, d.id, &mut log);
            r.freed += f;
            r.files += n;
            r.skipped += s;
        }
        r.done.push(d.id.into());
        if d.id == "logs" {
            for f in thumbcache_files() {
                let len = std::fs::metadata(&f).map(|m| m.len()).unwrap_or(0);
                if std::fs::remove_file(&f).is_ok() {
                    r.freed += len;
                    r.files += 1;
                    log.line(d.id, &f, len, "da_xoa");
                } else {
                    r.skipped += 1;
                }
            }
        }
    }
    r
}

pub fn is_admin_id(id: &str) -> bool {
    defs().iter().any(|d| d.id == id && d.admin)
}

/// chạy lại S.ynk.exe với quyền admin để dọn các mục admin; chờ xong rồi đọc kết quả JSON
fn clean_elevated(ids: &[String], log_file: &Path) -> CleanResult {
    use windows::Win32::Foundation::{CloseHandle, WAIT_OBJECT_0};
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let out = std::env::temp_dir().join(format!("synk-clean-{}.json", std::process::id()));
    let _ = std::fs::remove_file(&out);
    let Ok(exe) = std::env::current_exe() else { return CleanResult { notes: vec!["không tìm thấy S.ynk.exe".into()], ..Default::default() } };
    let params = format!("--clean-admin \"{}\" \"{}\" \"{}\"", ids.join(","), log_file.display(), out.display());
    let (verb, file, par) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&params));
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(par.as_ptr()),
        nShow: 0,
        ..Default::default()
    };
    if unsafe { ShellExecuteExW(&mut sei) }.is_err() {
        return CleanResult { notes: vec!["Bạn đã huỷ hộp UAC — bỏ qua các mục cần quyền admin".into()], ..Default::default() };
    }
    unsafe {
        if WaitForSingleObject(sei.hProcess, 10 * 60 * 1000) == WAIT_OBJECT_0 {
            let mut code = 0u32;
            let _ = GetExitCodeProcess(sei.hProcess, &mut code);
        }
        let _ = CloseHandle(sei.hProcess);
    }
    std::fs::read_to_string(&out)
        .ok()
        .and_then(|s| serde_json::from_str::<CleanResult>(&s).ok())
        .map(|r| {
            let _ = std::fs::remove_file(&out);
            r
        })
        .unwrap_or_else(|| CleanResult { notes: vec!["Phần dọn quyền admin không trả kết quả".into()], ..Default::default() })
}

/// điểm vào khi S.ynk.exe được chạy lại với quyền admin: `--clean-admin <ids> <log> <out.json>`
pub fn admin_entry(args: &[String]) -> bool {
    let Some(i) = args.iter().position(|a| a == "--clean-admin") else { return false };
    let ids: Vec<String> = args.get(i + 1).map(|s| s.split(',').map(String::from).collect()).unwrap_or_default();
    let log = PathBuf::from(args.get(i + 2).cloned().unwrap_or_default());
    let out = PathBuf::from(args.get(i + 3).cloned().unwrap_or_default());
    let r = clean_ids(&ids, &log);
    let _ = std::fs::write(out, serde_json::to_string(&r).unwrap_or_default());
    true
}

/* ------------------------------ lệnh cho giao diện ------------------------------ */

pub fn cl_scan() -> Vec<Cat> {
    crate::util::now(scan).unwrap_or_default()
}

pub fn cl_clean(ids: Vec<String>) -> CleanResult {
    crate::util::now(move || {
        let log = log_path();
        let (adm, normal): (Vec<String>, Vec<String>) = ids.into_iter().partition(|i| is_admin_id(i));
        let mut r = clean_ids(&normal, &log);
        if !adm.is_empty() {
            let a = clean_elevated(&adm, &log);
            r.freed += a.freed;
            r.files += a.files;
            r.skipped += a.skipped;
            r.notes.extend(a.notes);
            r.done.extend(a.done);
        }
        r.log = log.display().to_string();
        r
    })
    .unwrap_or_default()
}

#[derive(Serialize)]
pub struct Disk {
    pub total: u64,
    pub free: u64,
    pub temp: u64,
}

/// dung lượng ổ hệ thống + file tạm của bạn (cho thẻ Tăng tốc)
pub fn cl_disk() -> Disk {
    crate::util::now(|| {
        let sys_l = std::env::var("SystemDrive").ok().and_then(|s| s.chars().next()).unwrap_or('C');
        let d = crate::drives::info(sys_l);
        Disk { total: d.as_ref().map(|d| d.total).unwrap_or(0), free: d.map(|d| d.free).unwrap_or(0), temp: dir_size(&std::env::temp_dir(), Some(DAY)).0 }
    })
    .unwrap_or(Disk { total: 0, free: 0, temp: 0 })
}

/// 1.0.9 — ổ C chia theo loại (kiểu "Bộ nhớ" trên điện thoại): (khoá, byte) cho
/// sys (Windows + pagefile/hiberfil/swapfile) · app (Program Files, ProgramData, AppData\Local\Programs) · game (Steam, Epic,
/// XboxGames, Riot) · media (Ảnh, Video, Nhạc) · docs (Tài liệu, Màn hình nền, Tải về) · data (AppData còn lại).
/// "Khác" giao diện tự tính = đã dùng − tổng. Đi cả cây thư mục → chạy nền, mất 10–60 s lần đầu.
pub fn usage() -> Vec<(&'static str, u64)> {
    let sys_l = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".into());
    let root = PathBuf::from(format!("{sys_l}\\"));
    let up = env("USERPROFILE");
    let local = env("LOCALAPPDATA");
    let file = |p: PathBuf| std::fs::metadata(p).map(|m| m.len()).unwrap_or(0);
    // 1.0.15: đo song song từng thư mục gốc (trước: tuần tự → ổ C lớn mất vài phút, giao diện kẹt "đang tính…")
    let dirs: Vec<PathBuf> = vec![
        root.join(r"Program Files (x86)\Steam\steamapps"), // 0..5 game
        root.join(r"Program Files\Epic Games"),
        root.join("XboxGames"),
        root.join("Riot Games"),
        root.join(r"Program Files (x86)\Origin Games"),
        local.join("Programs"),            // 5
        root.join("Program Files"),        // 6
        root.join("Program Files (x86)"),  // 7
        root.join("ProgramData"),          // 8
        win_dir(),                         // 9
        up.join("Pictures"),               // 10
        up.join("Videos"),
        up.join("Music"),
        up.join("Documents"),              // 13
        up.join("Desktop"),
        up.join("Downloads"),
        local.clone(),                     // 16
        env("APPDATA"),
        up.join(r"AppData\LocalLow"),
    ];
    let sz: Vec<u64> = std::thread::scope(|sc| {
        let hs: Vec<_> = dirs.iter().map(|d| sc.spawn(move || if d.exists() { dir_size(d, None).0 } else { 0 })).collect();
        hs.into_iter().map(|h| h.join().unwrap_or(0)).collect()
    });
    let game: u64 = sz[0..5].iter().sum();
    let progs_user = sz[5];
    let app = (sz[6] + sz[7] + sz[8] + progs_user).saturating_sub(game);
    let sys = sz[9] + file(root.join("pagefile.sys")) + file(root.join("hiberfil.sys")) + file(root.join("swapfile.sys"));
    let media = sz[10] + sz[11] + sz[12];
    let docs = sz[13] + sz[14] + sz[15];
    let data = (sz[16] + sz[17] + sz[18]).saturating_sub(progs_user);
    let v = vec![("sys", sys), ("app", app), ("game", game), ("media", media), ("docs", docs), ("data", data)];
    let _ = std::fs::write(usage_cache_path(), v.iter().map(|(k, b)| format!("{k}={b}")).collect::<Vec<_>>().join("\n"));
    v
}

fn usage_cache_path() -> PathBuf {
    env("LOCALAPPDATA").join("S.ynk").join("o-c-theo-loai.txt")
}

/// 1.0.15: kết quả chia loại lần trước (hiện ngay khi mở tab, tính lại ở nền) — rỗng nếu chưa có.
pub fn usage_cached() -> Vec<(&'static str, u64)> {
    let Ok(t) = std::fs::read_to_string(usage_cache_path()) else { return Vec::new() };
    let keys = ["sys", "app", "game", "media", "docs", "data"];
    let mut v = Vec::new();
    for l in t.lines() {
        if let Some((k, b)) = l.split_once('=') {
            if let (Some(k), Ok(b)) = (keys.iter().find(|x| **x == k), b.trim().parse::<u64>()) {
                v.push((*k, b));
            }
        }
    }
    if v.len() == keys.len() { v } else { Vec::new() }
}

/// mở thư mục chứa file (Explorer chọn sẵn file)
pub fn cl_reveal(path: String) {
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{path}")).spawn();
}

/// chuyển 1 file vào Thùng rác (người dùng bấm từng file, đã xác nhận ở giao diện).
/// File quá lớn cho thùng rác: Windows hỏi trước khi xoá hẳn (FOF_WANTNUKEWARNING).
pub fn cl_recycle(path: String) -> Result<(), String> {
    use windows::Win32::UI::Shell::{SHFileOperationW, FOF_ALLOWUNDO, FOF_NOCONFIRMATION, FOF_NOERRORUI, FOF_SILENT, FO_DELETE, FOF_WANTNUKEWARNING, SHFILEOPSTRUCTW};
    let mut from: Vec<u16> = path.encode_utf16().collect();
    from.extend([0, 0]); // danh sách kết thúc bằng 2 số 0
    let mut op = SHFILEOPSTRUCTW {
        wFunc: FO_DELETE,
        pFrom: PCWSTR(from.as_ptr()),
        fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING).0 as u16,
        ..Default::default()
    };
    let len = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
    let r = unsafe { SHFileOperationW(&mut op) };
    let mut log = Logger::open(&log_path());
    log.line("thung_rac", Path::new(&path), len, if r == 0 { "vao_thung_rac" } else { "loi" });
    if r == 0 && !Path::new(&path).exists() {
        Ok(())
    } else {
        Err(format!("Không chuyển được vào Thùng rác (mã {r}) — file có thể đang mở"))
    }
}
