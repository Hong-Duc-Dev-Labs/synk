//! App khởi động cùng máy + Tăng tốc (GĐ 8, kế hoạch mục 5).
//! Bật/tắt bằng CÙNG cơ chế với Task Manager: khoá StartupApproved (giá trị nhị phân 12 byte, byte đầu chẵn = bật,
//! lẻ = tắt) → Task Manager hiện đúng, đảo lại được. Mục của máy (HKLM, thư mục Startup chung) cần admin → hộp UAC.

use std::path::{Path, PathBuf};

use serde::Serialize;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::*;

use crate::util::wide;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";

#[derive(Serialize, Clone)]
pub struct Su {
    /// "<nguồn>|<tên giá trị hoặc tên file>"
    pub id: String,
    pub name: String,
    pub publisher: String,
    pub cmd: String,
    pub on: bool,
    pub admin: bool,
    /// safe = an toàn để tắt · warn = driver / bảo mật, nên giữ
    pub hint: &'static str,
}

struct Key(HKEY);
impl Drop for Key {
    fn drop(&mut self) {
        unsafe {
            let _ = RegCloseKey(self.0);
        }
    }
}
fn open(root: HKEY, path: &str, write: bool) -> Option<Key> {
    let w = wide(path);
    let mut k = HKEY::default();
    let sam = if write { KEY_READ | KEY_SET_VALUE } else { KEY_READ };
    let r = unsafe { RegOpenKeyExW(root, PCWSTR(w.as_ptr()), Some(0), sam, &mut k) };
    (r == ERROR_SUCCESS).then_some(Key(k))
}
fn create(root: HKEY, path: &str) -> Option<Key> {
    let w = wide(path);
    let mut k = HKEY::default();
    let r = unsafe { RegCreateKeyExW(root, PCWSTR(w.as_ptr()), Some(0), PCWSTR::null(), REG_OPTION_NON_VOLATILE, KEY_READ | KEY_SET_VALUE, None, &mut k, None) };
    (r == ERROR_SUCCESS).then_some(Key(k))
}

/// mọi giá trị (tên, dữ liệu thô) của 1 khoá
fn values(k: &Key) -> Vec<(String, Vec<u8>)> {
    let mut out = Vec::new();
    for i in 0.. {
        let mut name = vec![0u16; 512];
        let mut nlen = name.len() as u32;
        let mut data = vec![0u8; 4096];
        let mut dlen = data.len() as u32;
        let r = unsafe { RegEnumValueW(k.0, i, Some(PWSTR(name.as_mut_ptr())), &mut nlen, None, None, Some(data.as_mut_ptr()), Some(&mut dlen)) };
        if r != ERROR_SUCCESS {
            break;
        }
        data.truncate(dlen as usize);
        out.push((String::from_utf16_lossy(&name[..nlen as usize]), data));
    }
    out
}
fn reg_str(d: &[u8]) -> String {
    let u: Vec<u16> = d.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    crate::util::from_wide(&u)
}

/// %ProgramFiles% … → đường dẫn thật
pub(crate) fn expand(s: &str) -> String {
    let mut out = String::new();
    let mut rest = s;
    while let Some(a) = rest.find('%') {
        out.push_str(&rest[..a]);
        let after = &rest[a + 1..];
        match after.find('%') {
            Some(b) => {
                let var = &after[..b];
                out.push_str(&std::env::var(var).unwrap_or_else(|_| format!("%{var}%")));
                rest = &after[b + 1..];
            }
            None => {
                out.push_str(&rest[a..]);
                rest = "";
            }
        }
    }
    out.push_str(rest);
    out
}
/// tách đường dẫn exe khỏi dòng lệnh
fn exe_of(cmd: &str) -> PathBuf {
    let c = expand(cmd.trim());
    if let Some(r) = c.strip_prefix('"') {
        return PathBuf::from(r.split('"').next().unwrap_or(""));
    }
    let low = c.to_ascii_lowercase();
    match low.find(".exe") {
        Some(i) => PathBuf::from(&c[..i + 4]),
        None => PathBuf::from(c.split(' ').next().unwrap_or("")),
    }
}

fn hint(name: &str, pubr: &str) -> &'static str {
    let s = format!("{name} {pubr}").to_lowercase();
    const WARN: &[&str] = &["realtek", "nvidia", "amd ", "radeon", "intel", "synaptics", "elan", "securityhealth", "windows security", "defender", "audio", "driver", "bluetooth"];
    const SAFE: &[&str] = &["adobe", "creative cloud", "steam", "discord", "spotify", "epic games", "battle.net", "ea app", "origin", "teams", "zoom", "skype", "telegram", "zalo", "messenger", "dropbox", "google drive", "update", "updater"];
    if WARN.iter().any(|w| s.contains(w)) {
        "warn"
    } else if SAFE.iter().any(|w| s.contains(w)) {
        "safe"
    } else {
        ""
    }
}

/// (gốc registry, khoá Run, khoá StartupApproved con, mã nguồn, cần admin)
fn run_sources() -> [(HKEY, &'static str, &'static str, &'static str, bool); 3] {
    [(HKEY_CURRENT_USER, RUN, "Run", "hkcu", false), (HKEY_LOCAL_MACHINE, RUN, "Run", "hklm", true), (HKEY_LOCAL_MACHINE, RUN32, "Run32", "hklm32", true)]
}
fn folder_sources() -> [(PathBuf, HKEY, &'static str, bool); 2] {
    let app = PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default());
    let pd = PathBuf::from(std::env::var_os("ProgramData").unwrap_or_default());
    [
        (app.join(r"Microsoft\Windows\Start Menu\Programs\Startup"), HKEY_CURRENT_USER, "folder", false),
        (pd.join(r"Microsoft\Windows\Start Menu\Programs\StartUp"), HKEY_LOCAL_MACHINE, "folder_all", true),
    ]
}

fn approved(root: HKEY, sub: &str) -> Vec<(String, bool)> {
    open(root, &format!(r"{APPROVED}\{sub}"), false)
        .map(|k| values(&k).into_iter().map(|(n, d)| (n.to_lowercase(), d.first().map(|b| b % 2 == 0).unwrap_or(true))).collect())
        .unwrap_or_default()
}

pub fn list() -> Vec<Su> {
    let mut out = Vec::new();
    for (root, path, sub, src, admin) in run_sources() {
        let ok = approved(root, sub);
        let Some(k) = open(root, path, false) else { continue };
        for (name, data) in values(&k) {
            let cmd = reg_str(&data);
            let exe = exe_of(&cmd);
            let desc = crate::util::ver_str(&exe, "FileDescription").filter(|d| d.len() > 2).unwrap_or_else(|| name.clone());
            let publisher = crate::util::ver_str(&exe, "CompanyName").unwrap_or_default();
            let on = ok.iter().find(|(n, _)| *n == name.to_lowercase()).map(|(_, b)| *b).unwrap_or(true);
            out.push(Su { id: format!("{src}|{name}"), hint: hint(&desc, &publisher), name: desc, publisher, cmd, on, admin });
        }
    }
    for (dir, root, src, admin) in folder_sources() {
        let ok = approved(root, "StartupFolder");
        let Ok(rd) = std::fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            let file = e.file_name().to_string_lossy().to_string();
            if file.eq_ignore_ascii_case("desktop.ini") {
                continue;
            }
            let name = Path::new(&file).file_stem().map(|s| s.to_string_lossy().to_string()).unwrap_or(file.clone());
            let on = ok.iter().find(|(n, _)| *n == file.to_lowercase()).map(|(_, b)| *b).unwrap_or(true);
            out.push(Su { id: format!("{src}|{file}"), hint: hint(&name, ""), name, publisher: "thư mục Startup".into(), cmd: e.path().display().to_string(), on, admin });
        }
    }
    out.sort_by(|a, b| b.on.cmp(&a.on).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    out
}

/// ghi trạng thái bật/tắt vào StartupApproved (giống Task Manager). Cần admin cho mục của máy.
pub fn set(id: &str, on: bool) -> Result<(), String> {
    let (src, name) = id.split_once('|').ok_or("mã không hợp lệ")?;
    let (root, sub) = match src {
        "hkcu" => (HKEY_CURRENT_USER, "Run"),
        "hklm" => (HKEY_LOCAL_MACHINE, "Run"),
        "hklm32" => (HKEY_LOCAL_MACHINE, "Run32"),
        "folder" => (HKEY_CURRENT_USER, "StartupFolder"),
        "folder_all" => (HKEY_LOCAL_MACHINE, "StartupFolder"),
        _ => return Err("nguồn lạ".into()),
    };
    let k = create(root, &format!(r"{APPROVED}\{sub}")).ok_or("không mở được khoá StartupApproved (cần quyền admin?)")?;
    let mut v = [0u8; 12];
    v[0] = if on { 2 } else { 3 };
    if !on {
        // Task Manager ghi kèm thời điểm tắt (FILETIME)
        use windows::Win32::System::SystemInformation::GetSystemTimeAsFileTime;
        let ft = unsafe { GetSystemTimeAsFileTime() };
        v[4..8].copy_from_slice(&ft.dwLowDateTime.to_le_bytes());
        v[8..12].copy_from_slice(&ft.dwHighDateTime.to_le_bytes());
    }
    let w = wide(name);
    let r = unsafe { RegSetValueExW(k.0, PCWSTR(w.as_ptr()), Some(0), REG_BINARY, Some(&v)) };
    if r == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("ghi registry lỗi {}", r.0))
    }
}

/// S.ynk.exe chạy lại với quyền admin: `--su-set <id> <1|0>`
pub fn admin_entry(args: &[String]) -> bool {
    let Some(i) = args.iter().position(|a| a == "--su-set") else { return false };
    let id = args.get(i + 1).cloned().unwrap_or_default();
    let on = args.get(i + 2).map(|s| s == "1").unwrap_or(true);
    std::process::exit(if set(&id, on).is_ok() { 0 } else { 1 });
}

fn set_elevated(id: &str, on: bool) -> Result<(), String> {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::Threading::{GetExitCodeProcess, WaitForSingleObject};
    use windows::Win32::UI::Shell::{ShellExecuteExW, SEE_MASK_NOCLOSEPROCESS, SHELLEXECUTEINFOW};
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let params = format!("--su-set \"{}\" {}", id.replace('"', ""), if on { 1 } else { 0 });
    let (verb, file, par) = (wide("runas"), wide(&exe.to_string_lossy()), wide(&params));
    let mut sei = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS,
        lpVerb: PCWSTR(verb.as_ptr()),
        lpFile: PCWSTR(file.as_ptr()),
        lpParameters: PCWSTR(par.as_ptr()),
        ..Default::default()
    };
    unsafe { ShellExecuteExW(&mut sei) }.map_err(|_| "Bạn đã huỷ hộp UAC".to_string())?;
    let mut code = 1u32;
    unsafe {
        WaitForSingleObject(sei.hProcess, 60_000);
        let _ = GetExitCodeProcess(sei.hProcess, &mut code);
        let _ = CloseHandle(sei.hProcess);
    }
    if code == 0 {
        Ok(())
    } else {
        Err("Không ghi được (quyền admin)".into())
    }
}

pub fn su_list() -> Vec<Su> {
    crate::util::now(list).unwrap_or_default()
}

pub fn su_set(id: String, on: bool, admin: bool) -> Result<(), String> {
    crate::util::now(move || if admin { set_elevated(&id, on) } else { set(&id, on) }).map_err(|e| e.to_string())?
}

/* ------------------------------ Tăng tốc: app đang ăn RAM/CPU nhiều nhất ------------------------------ */

#[derive(Serialize)]
pub struct TopApp {
    pub name: String,
    pub exe: String,
    pub pids: Vec<u32>,
    pub ram: u64,
    pub cpu: f32,
    pub count: usize,
}

pub fn cl_top() -> Vec<TopApp> {
    crate::util::now(|| {
        let mut sys = System::new();
        let kind = ProcessRefreshKind::nothing().with_memory().with_cpu().with_exe(UpdateKind::OnlyIfNotSet);
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
        std::thread::sleep(sysinfo::MINIMUM_CPU_UPDATE_INTERVAL.max(std::time::Duration::from_millis(300)));
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
        let cores = sys.cpus().len().max(1) as f32;
        let skip = ["system", "registry", "memory compression", "idle", "secure system", "s.ynk.exe", "msedgewebview2.exe", "dwm.exe", "csrss.exe", "svchost.exe", "lsass.exe", "wininit.exe", "services.exe", "smss.exe", "fontdrvhost.exe"];
        let mut groups: std::collections::HashMap<String, TopApp> = std::collections::HashMap::new();
        for (pid, p) in sys.processes() {
            let exe = p.name().to_string_lossy().to_string();
            if skip.contains(&exe.to_lowercase().as_str()) {
                continue;
            }
            let g = groups.entry(exe.to_lowercase()).or_insert_with(|| TopApp {
                name: p.exe().and_then(|e| crate::util::ver_str(e, "FileDescription")).filter(|d| d.len() > 2).unwrap_or_else(|| exe.trim_end_matches(".exe").to_string()),
                exe: exe.clone(),
                pids: vec![],
                ram: 0,
                cpu: 0.0,
                count: 0,
            });
            g.pids.push(pid.as_u32());
            g.ram += p.memory();
            g.cpu += p.cpu_usage() / cores;
            g.count += 1;
        }
        let mut v: Vec<TopApp> = groups.into_values().collect();
        v.sort_by(|a, b| b.ram.cmp(&a.ram));
        v.truncate(6);
        v
    })
    .unwrap_or_default()
}

/// gửi lệnh đóng lịch sự tới mọi tiến trình của app (app tự hỏi lưu). Trả về số cửa sổ đã gửi.
pub fn cl_close_app(pids: Vec<u32>) -> usize {
    crate::closeapp::close_windows(&pids).len()
}

/* ============================== Scheduled tasks (Task Scheduler COM) ============================== */

#[derive(Serialize, Clone, Debug)]
pub struct TaskItem {
    /// đường dẫn đầy đủ, vd "\Vendor\Updater"
    pub path: String,
    pub name: String,
    pub folder: String,
    /// đang bật (Enabled)
    pub on: bool,
    pub state: String,
}

/// Tác vụ không thuộc Microsoft (bỏ nhánh \Microsoft).
pub fn is_user_task(path: &str) -> bool {
    let p = path.trim();
    let l = p.to_ascii_lowercase();
    !p.is_empty() && l != "\\microsoft" && !l.starts_with("\\microsoft\\")
}

fn task_state_text(s: i32) -> &'static str {
    match s {
        1 => "Đã tắt",
        2 => "Chờ chạy",
        3 => "Sẵn sàng",
        4 => "Đang chạy",
        _ => "Không rõ",
    }
}

pub fn list_tasks() -> Result<Vec<TaskItem>, String> {
    use windows::core::BSTR;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::TaskScheduler::{ITaskFolder, TaskScheduler, ITaskService};
    use windows::Win32::System::Variant::VARIANT;

    unsafe fn walk(f: &ITaskFolder, depth: usize, out: &mut Vec<TaskItem>) -> windows::core::Result<()> {
        use windows::Win32::System::TaskScheduler::TASK_ENUM_HIDDEN;
        if depth > 8 {
            return Ok(());
        }
        let fp = f.Path().map(|b| b.to_string()).unwrap_or_default();
        if !is_user_task(&fp) && !fp.is_empty() {
            return Ok(());
        }
        if let Ok(tasks) = f.GetTasks(TASK_ENUM_HIDDEN.0) {
            let n = tasks.Count().unwrap_or(0);
            for i in 0..n {
                let Ok(t) = tasks.get_Item(&VARIANT::from(i)) else { continue };
                let path = t.Path().map(|b| b.to_string()).unwrap_or_default();
                if !is_user_task(&path) {
                    continue;
                }
                let name = t.Name().map(|b| b.to_string()).unwrap_or_else(|_| path.rsplit('\\').next().unwrap_or("").to_string());
                let folder = path.rsplit_once('\\').map(|(a, _)| if a.is_empty() { "\\" } else { a }).unwrap_or("\\").to_string();
                let on = t.Enabled().map(|b| b.as_bool()).unwrap_or(true);
                let state = t.State().map(|s| task_state_text(s.0)).unwrap_or("Không rõ").to_string();
                out.push(TaskItem { path, name, folder, on, state });
            }
        }
        if let Ok(fs) = f.GetFolders(TASK_ENUM_HIDDEN.0) {
            let n = fs.Count().unwrap_or(0);
            for i in 0..n {
                if let Ok(sub) = fs.get_Item(&VARIANT::from(i)) {
                    let _ = walk(&sub, depth + 1, out);
                }
            }
        }
        Ok(())
    }

    let r = (|| -> windows::core::Result<Vec<TaskItem>> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let svc: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let empty = VARIANT::default();
            svc.Connect(&empty, &empty, &empty, &empty)?;
            let root = svc.GetFolder(&BSTR::from("\\"))?;
            let mut out = Vec::new();
            walk(&root, 0, &mut out)?;
            out.sort_by(|a, b| a.folder.to_lowercase().cmp(&b.folder.to_lowercase()).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
            CoUninitialize();
            Ok(out)
        }
    })();
    r.map_err(|e| format!("không đọc được danh sách tác vụ: {}", e.message()))
}

/// Bật/tắt một tác vụ (không phải Microsoft). Tác vụ hệ thống thường cần quyền admin.
pub fn set_task(path: &str, on: bool) -> Result<(), String> {
    use windows::core::BSTR;
    use windows::Win32::Foundation::VARIANT_BOOL;
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED};
    use windows::Win32::System::TaskScheduler::{TaskScheduler, ITaskService};
    use windows::Win32::System::Variant::VARIANT;
    if !is_user_task(path) {
        return Err("không đụng tác vụ của Microsoft".into());
    }
    let r = (|| -> windows::core::Result<()> {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
            let svc: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
            let empty = VARIANT::default();
            svc.Connect(&empty, &empty, &empty, &empty)?;
            let root = svc.GetFolder(&BSTR::from("\\"))?;
            let t = root.GetTask(&BSTR::from(path))?;
            t.SetEnabled(VARIANT_BOOL(if on { -1 } else { 0 }))?;
            CoUninitialize();
            Ok(())
        }
    })();
    r.map_err(|e| {
        let code = e.code().0 as u32 & 0xFFFF;
        if code == 5 {
            "Windows từ chối — cần quyền admin để đổi tác vụ này".to_string()
        } else {
            format!("không đổi được tác vụ: {}", e.message())
        }
    })
}

/* ============================== Dịch vụ (SCM, lọc bỏ dịch vụ Microsoft) ============================== */

#[derive(Serialize, Clone, Debug)]
pub struct ServiceItem {
    pub name: String,
    pub display: String,
    /// running · stopped · starting · stopping · paused · …
    pub state: String,
    /// auto · manual · disabled · boot · system
    pub start: String,
    pub delayed: bool,
    pub pid: u32,
    pub binary: String,
    pub driver: bool,
}

fn reg_dword(sub: &str, name: &str) -> Option<u32> {
    let (s, n) = (wide(sub), wide(name));
    let mut v = 0u32;
    let mut len = 4u32;
    let r = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(s.as_ptr()), PCWSTR(n.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut v as *mut u32 as *mut core::ffi::c_void), Some(&mut len)) };
    (r == ERROR_SUCCESS).then_some(v)
}

fn svc_state_text(s: u32) -> &'static str {
    match s {
        1 => "stopped",
        2 => "starting",
        3 => "stopping",
        4 => "running",
        5 => "continuing",
        6 => "pausing",
        7 => "paused",
        _ => "unknown",
    }
}

fn svc_start_key(s: u32) -> &'static str {
    match s {
        0 => "boot",
        1 => "system",
        2 => "auto",
        3 => "manual",
        4 => "disabled",
        _ => "unknown",
    }
}

/// Dịch vụ có phải của Microsoft không (theo CompanyName của file thực thi; không rõ + nằm trong Windows → coi là của Microsoft).
pub fn is_ms_binary(binary: &str, cache: &mut std::collections::HashMap<String, bool>) -> bool {
    if binary.trim().is_empty() {
        return true;
    }
    let exe = exe_of(binary);
    let key = exe.to_string_lossy().to_ascii_lowercase();
    if let Some(v) = cache.get(&key) {
        return *v;
    }
    let low = key.trim_matches('"').to_string();
    let in_win = low.starts_with(r"c:\windows\") || low.starts_with(r"\systemroot\") || low.starts_with(r"%systemroot%\") || low.starts_with(r"\??\c:\windows\");
    let ms = match crate::util::ver_str(&exe, "CompanyName") {
        Some(c) => c.to_ascii_lowercase().contains("microsoft"),
        None => in_win,
    };
    cache.insert(key, ms);
    ms
}

/// Danh sách dịch vụ không thuộc Windows (kèm trạng thái, kiểu khởi động, tiến trình).
pub fn list_services() -> Result<Vec<ServiceItem>, String> {
    use windows::Win32::System::Services::*;
    let r = (|| -> windows::core::Result<Vec<ServiceItem>> {
        unsafe {
            let scm = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT | SC_MANAGER_ENUMERATE_SERVICE)?;
            let svc_type = ENUM_SERVICE_TYPE(SERVICE_WIN32.0 | SERVICE_DRIVER.0);
            let mut needed = 0u32;
            let mut returned = 0u32;
            let mut resume = 0u32;
            let mut raw: Vec<u64> = Vec::new();
            let mut ok = false;
            for _ in 0..5 {
                let words = ((needed as usize).max(256 * 1024) / 8) + 16;
                let mut buf = vec![0u64; words];
                let bytes = std::slice::from_raw_parts_mut(buf.as_mut_ptr() as *mut u8, buf.len() * 8);
                match EnumServicesStatusExW(scm, SC_ENUM_PROCESS_INFO, svc_type, SERVICE_STATE_ALL, Some(bytes), &mut needed, &mut returned, Some(&mut resume), PCWSTR::null()) {
                    Ok(()) => {
                        raw = buf;
                        ok = true;
                        break;
                    }
                    Err(e) => {
                        if (e.code().0 as u32 & 0xFFFF) != 122 {
                            let _ = CloseServiceHandle(scm);
                            return Err(e);
                        }
                    }
                }
            }
            if !ok {
                let _ = CloseServiceHandle(scm);
                return Ok(Vec::new());
            }
            let n = returned as usize;
            let items = std::slice::from_raw_parts(raw.as_ptr() as *const ENUM_SERVICE_STATUS_PROCESSW, n);
            let mut out = Vec::new();
            let mut cache: std::collections::HashMap<String, bool> = std::collections::HashMap::new();
            for it in items {
                let name = it.lpServiceName.to_string().unwrap_or_default();
                let display = it.lpDisplayName.to_string().unwrap_or_default();
                let st = it.ServiceStatusProcess;
                // đọc cấu hình: đường dẫn binary + kiểu khởi động
                let wn = wide(&name);
                let (start, binary) = match OpenServiceW(scm, PCWSTR(wn.as_ptr()), SERVICE_QUERY_CONFIG) {
                    Ok(h) => {
                        let mut need = 0u32;
                        let _ = QueryServiceConfigW(h, None, 0, &mut need);
                        let mut words = vec![0u64; (need as usize / 8) + 16];
                        let mut q = (0u32, String::new());
                        if need > 0 {
                            let ptr = words.as_mut_ptr() as *mut QUERY_SERVICE_CONFIGW;
                            if QueryServiceConfigW(h, Some(ptr), (words.len() * 8) as u32, &mut need).is_ok() {
                                q = ((*ptr).dwStartType.0, (*ptr).lpBinaryPathName.to_string().unwrap_or_default());
                            }
                        }
                        let _ = CloseServiceHandle(h);
                        q
                    }
                    Err(_) => (0, String::new()),
                };
                if is_ms_binary(&binary, &mut cache) {
                    continue;
                }
                let src = (st.dwServiceType.0 & SERVICE_DRIVER.0) != 0;
                let delayed = reg_dword(&format!(r"SYSTEM\CurrentControlSet\Services\{name}"), "DelayedAutoStart").unwrap_or(0) != 0;
                if start == 0 {
                    // không mở được cấu hình → tra registry
                    let start = reg_dword(&format!(r"SYSTEM\CurrentControlSet\Services\{name}"), "Start").unwrap_or(3);
                    out.push(ServiceItem {
                        name: name.clone(),
                        display: if display.is_empty() { name.clone() } else { display },
                        state: svc_state_text(st.dwCurrentState.0).into(),
                        start: svc_start_key(start).into(),
                        delayed,
                        pid: st.dwProcessId,
                        binary: binary.clone(),
                        driver: src,
                    });
                } else {
                    out.push(ServiceItem {
                        name: name.clone(),
                        display: if display.is_empty() { name.clone() } else { display },
                        state: svc_state_text(st.dwCurrentState.0).into(),
                        start: svc_start_key(start).into(),
                        delayed,
                        pid: st.dwProcessId,
                        binary,
                        driver: src,
                    });
                }
            }
            let _ = CloseServiceHandle(scm);
            out.sort_by(|a, b| a.display.to_lowercase().cmp(&b.display.to_lowercase()));
            Ok(out)
        }
    })();
    r.map_err(|e| format!("không đọc được danh sách dịch vụ: {}", e.message()))
}

fn open_service(name: &str, access: u32) -> Result<(windows::Win32::System::Services::SC_HANDLE, windows::Win32::System::Services::SC_HANDLE), String> {
    use windows::Win32::System::Services::*;
    unsafe {
        let scm = OpenSCManagerW(PCWSTR::null(), PCWSTR::null(), SC_MANAGER_CONNECT).map_err(|e| format!("không mở được SCM (cần quyền admin?): {}", e.message()))?;
        let w = wide(name);
        match OpenServiceW(scm, PCWSTR(w.as_ptr()), access) {
            Ok(h) => Ok((scm, h)),
            Err(e) => {
                let _ = CloseServiceHandle(scm);
                let code = e.code().0 as u32 & 0xFFFF;
                Err(if code == 5 { "cần quyền admin để đổi dịch vụ này".to_string() } else { format!("không mở được dịch vụ: {}", e.message()) })
            }
        }
    }
}

/// Đổi kiểu khởi động: "auto" | "manual" | "disabled" (thường cần quyền admin).
pub fn service_set_start(name: &str, start: &str) -> Result<(), String> {
    use windows::Win32::System::Services::*;
    let st = match start {
        "auto" => SERVICE_AUTO_START,
        "manual" => SERVICE_DEMAND_START,
        "disabled" => SERVICE_DISABLED,
        _ => return Err("kiểu khởi động không hợp lệ".into()),
    };
    let (scm, h) = open_service(name, SERVICE_CHANGE_CONFIG)?;
    let r = unsafe {
        ChangeServiceConfigW(
            h,
            ENUM_SERVICE_TYPE(SERVICE_NO_CHANGE),
            st,
            SERVICE_ERROR(SERVICE_NO_CHANGE),
            PCWSTR::null(),
            PCWSTR::null(),
            None,
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
            PCWSTR::null(),
        )
    };
    unsafe {
        let _ = CloseServiceHandle(h);
        let _ = CloseServiceHandle(scm);
    }
    r.map_err(|e| {
        let code = e.code().0 as u32 & 0xFFFF;
        if code == 5 {
            "cần quyền admin để đổi kiểu khởi động".into()
        } else {
            format!("không đổi được kiểu khởi động: {}", e.message())
        }
    })
}

pub fn service_start(name: &str) -> Result<(), String> {
    use windows::Win32::System::Services::*;
    let (scm, h) = open_service(name, SERVICE_START)?;
    let r = unsafe { StartServiceW(h, None) };
    unsafe {
        let _ = CloseServiceHandle(h);
        let _ = CloseServiceHandle(scm);
    }
    match r {
        Ok(()) => Ok(()),
        Err(e) if (e.code().0 as u32 & 0xFFFF) == 1056 => Ok(()), // đã chạy
        Err(e) => {
            let code = e.code().0 as u32 & 0xFFFF;
            if code == 5 {
                Err("cần quyền admin để bật dịch vụ này".into())
            } else {
                Err(format!("không bật được dịch vụ: {}", e.message()))
            }
        }
    }
}

pub fn service_stop(name: &str) -> Result<(), String> {
    use windows::Win32::System::Services::*;
    let (scm, h) = open_service(name, SERVICE_STOP)?;
    let mut status = SERVICE_STATUS {
        dwServiceType: ENUM_SERVICE_TYPE(0),
        dwCurrentState: SERVICE_STATUS_CURRENT_STATE(0),
        dwControlsAccepted: 0,
        dwWin32ExitCode: 0,
        dwServiceSpecificExitCode: 0,
        dwCheckPoint: 0,
        dwWaitHint: 0,
    };
    let r = unsafe { ControlService(h, SERVICE_CONTROL_STOP, &mut status) };
    unsafe {
        let _ = CloseServiceHandle(h);
        let _ = CloseServiceHandle(scm);
    }
    match r {
        Ok(()) => Ok(()),
        Err(e) if (e.code().0 as u32 & 0xFFFF) == 1062 => Ok(()), // chưa chạy
        Err(e) => {
            let code = e.code().0 as u32 & 0xFFFF;
            if code == 5 {
                Err("cần quyền admin để tắt dịch vụ này".into())
            } else {
                Err(format!("không tắt được dịch vụ: {}", e.message()))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loc_tac_vu_nguoi_dung() {
        assert!(is_user_task(r"\Adobe\Acrobat Update"));
        assert!(is_user_task(r"\GoogleUpdateTaskMachineUA"));
        assert!(!is_user_task(r"\Microsoft\Windows\UpdateOrchestrator\Schedule Scan"));
        assert!(!is_user_task(r"\Microsoft"));
        assert!(!is_user_task(""));
    }

    #[test]
    fn nhan_dien_binary_cua_microsoft() {
        let mut cache = std::collections::HashMap::new();
        assert!(is_ms_binary("", &mut cache));
        assert!(is_ms_binary(r"\SystemRoot\System32\svchost.exe -k netsvcs", &mut cache));
        // file không tồn tại ngoài Windows → không coi là Microsoft
        assert!(!is_ms_binary(r"D:\SomeApp\someapp.exe --service", &mut cache));
    }
}
