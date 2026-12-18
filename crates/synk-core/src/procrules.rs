//! Quy tắc tiến trình: độ ưu tiên + chế độ tiết kiệm năng lượng (EcoQoS / efficiency mode) theo tên exe,
//! tự áp dụng khi tiến trình khởi động (luồng theo dõi Toolhelp, quét 3 s/lần).
//! Lưu `%LOCALAPPDATA%\S.ynk\proc-rules.json`.

use std::collections::{HashMap, HashSet};
use std::ffi::c_void;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, Process32FirstW, Process32NextW, PROCESSENTRY32W, TH32CS_SNAPPROCESS,
};
use windows::Win32::System::Threading::*;

/// Các mức ưu tiên hiển thị trong menu (khoá lưu trong quy tắc → nhãn tiếng Việt).
pub const PRIORITIES: [(&str, &str); 5] = [
    ("idle", "Thấp"),
    ("below", "Dưới bình thường"),
    ("normal", "Bình thường"),
    ("above", "Trên bình thường"),
    ("high", "Cao"),
];

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Default)]
pub struct Rule {
    /// tên file exe (chữ thường), vd "chrome.exe"
    pub exe: String,
    /// "idle" | "below" | "normal" | "above" | "high" | rỗng = không đặt
    pub priority: String,
    /// Some(true) = bật EcoQoS, Some(false) = tắt, None = không đổi
    pub eco: Option<bool>,
}

#[derive(Clone, Debug)]
pub struct ProcRow {
    pub pid: u32,
    pub name: String,
    /// % CPU cả máy
    pub cpu: f32,
    /// MB working set
    pub ram: u32,
    pub priority: String,
    pub eco: bool,
}

fn rules_path() -> PathBuf {
    crate::settings::settings_file().with_file_name("proc-rules.json")
}

fn normalize_exe(s: &str) -> String {
    let p = s.trim().trim_matches('"');
    let base = p.rsplit(['\\', '/']).next().unwrap_or(p);
    base.to_ascii_lowercase()
}

/// Chuẩn hoá tên exe từ đường dẫn/tên tiến trình.
pub fn exe_key(s: &str) -> String {
    normalize_exe(s)
}

fn load_file(p: &Path) -> Vec<Rule> {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

fn save_file(p: &Path, rules: &[Rule]) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("json.tmp");
    if let Ok(txt) = serde_json::to_string_pretty(rules) {
        if std::fs::write(&tmp, txt).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

static RULES: LazyLock<Mutex<Vec<Rule>>> = LazyLock::new(|| Mutex::new(load_file(&rules_path())));

/// Danh sách quy tắc hiện có.
pub fn list_rules() -> Vec<Rule> {
    RULES.lock().unwrap().clone()
}

/// Thêm/cập nhật quy tắc cho `exe`; priority rỗng + eco None → xoá quy tắc.
pub fn set_rule(exe: &str, priority: &str, eco: Option<bool>) -> Vec<Rule> {
    let key = exe_key(exe);
    let mut g = RULES.lock().unwrap();
    g.retain(|r| r.exe != key);
    if !key.is_empty() && (!priority.is_empty() || eco.is_some()) {
        g.push(Rule { exe: key, priority: priority.to_string(), eco });
        g.sort_by(|a, b| a.exe.cmp(&b.exe));
    }
    let out = g.clone();
    save_file(&rules_path(), &out);
    out
}

pub fn remove_rule(exe: &str) -> Vec<Rule> {
    let key = exe_key(exe);
    let mut g = RULES.lock().unwrap();
    g.retain(|r| r.exe != key);
    let out = g.clone();
    save_file(&rules_path(), &out);
    out
}

/// Quy tắc khớp với tên exe (không phân biệt hoa thường, bỏ đường dẫn).
pub fn match_rule(exe: &str, rules: &[Rule]) -> Option<Rule> {
    let k = normalize_exe(exe);
    if k.is_empty() {
        return None;
    }
    rules.iter().find(|r| r.exe.eq_ignore_ascii_case(&k)).cloned()
}

fn prio_value(key: &str) -> Option<PROCESS_CREATION_FLAGS> {
    Some(match key {
        "idle" => IDLE_PRIORITY_CLASS,
        "below" => BELOW_NORMAL_PRIORITY_CLASS,
        "normal" => NORMAL_PRIORITY_CLASS,
        "above" => ABOVE_NORMAL_PRIORITY_CLASS,
        "high" => HIGH_PRIORITY_CLASS,
        _ => return None,
    })
}

fn prio_key(v: u32) -> &'static str {
    if v == IDLE_PRIORITY_CLASS.0 {
        "idle"
    } else if v == BELOW_NORMAL_PRIORITY_CLASS.0 {
        "below"
    } else if v == ABOVE_NORMAL_PRIORITY_CLASS.0 {
        "above"
    } else if v == HIGH_PRIORITY_CLASS.0 {
        "high"
    } else if v == REALTIME_PRIORITY_CLASS.0 {
        "realtime"
    } else {
        "normal"
    }
}

/// Nhãn tiếng Việt của khoá ưu tiên.
pub fn prio_label(key: &str) -> &'static str {
    PRIORITIES.iter().find(|(k, _)| *k == key).map(|(_, l)| *l).unwrap_or("Bình thường")
}

fn access() -> PROCESS_ACCESS_RIGHTS {
    PROCESS_ACCESS_RIGHTS(PROCESS_SET_INFORMATION.0 | PROCESS_QUERY_LIMITED_INFORMATION.0)
}

fn with_proc<T>(pid: u32, f: impl FnOnce(HANDLE) -> Result<T, String>) -> Result<T, String> {
    if pid == 0 {
        return Err("pid không hợp lệ".into());
    }
    unsafe {
        let h = OpenProcess(access(), false, pid).map_err(|e| format!("không mở được tiến trình (cần quyền admin?): {}", e.message()))?;
        let r = f(h);
        let _ = CloseHandle(h);
        r
    }
}

/// Đặt độ ưu tiên cho tiến trình đang chạy.
pub fn set_priority(pid: u32, key: &str) -> Result<(), String> {
    let v = prio_value(key).ok_or_else(|| "mức ưu tiên không hợp lệ".to_string())?;
    with_proc(pid, |h| unsafe { SetPriorityClass(h, v).map_err(|e| e.message().to_string()) }).map_err(|e| {
        if e.contains("không mở được") || e.contains("cần quyền") { format!("{e} — tiến trình hệ thống cần quyền admin") } else { format!("không đổi được độ ưu tiên: {e}") }
    })
}

/// Bật/tắt chế độ tiết kiệm (EcoQoS / efficiency mode, Win 11 22H2+).
pub fn set_eco(pid: u32, on: bool) -> Result<(), String> {
    with_proc(pid, |h| unsafe {
        let st = PROCESS_POWER_THROTTLING_STATE {
            Version: 1,
            ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            StateMask: if on { PROCESS_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
        };
        SetProcessInformation(h, ProcessPowerThrottling, &st as *const _ as *const c_void, std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32).map_err(|e| e.message().to_string())
    })
    .map_err(|e| format!("không đổi được chế độ tiết kiệm: {e}"))
}

/// Đọc mức ưu tiên + EcoQoS hiện tại (best-effort, không cần quyền đặc biệt).
pub fn read_state(pid: u32) -> (String, bool) {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else { return ("normal".into(), false) };
        let p = prio_key(GetPriorityClass(h)).to_string();
        let mut st = PROCESS_POWER_THROTTLING_STATE { Version: 1, ControlMask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED, StateMask: 0 };
        let ok = GetProcessInformation(h, ProcessPowerThrottling, &mut st as *mut _ as *mut c_void, std::mem::size_of::<PROCESS_POWER_THROTTLING_STATE>() as u32).is_ok();
        let _ = CloseHandle(h);
        (p, ok && (st.StateMask & PROCESS_POWER_THROTTLING_EXECUTION_SPEED) != 0)
    }
}

/// Áp dụng mức ưu tiên + EcoQoS (bỏ qua phần rỗng/None).
pub fn apply(pid: u32, priority: &str, eco: Option<bool>) -> Result<(), String> {
    let mut err: Option<String> = None;
    if !priority.is_empty() {
        if let Err(e) = set_priority(pid, priority) {
            err = Some(e);
        }
    }
    if let Some(on) = eco {
        if let Err(e) = set_eco(pid, on) {
            err = Some(match err {
                Some(a) => format!("{a}; {e}"),
                None => e,
            });
        }
    }
    match err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

static SYS: LazyLock<Mutex<System>> = LazyLock::new(|| Mutex::new(System::new()));
static FIRST_SNAP: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(true);

/// Ảnh chụp danh sách tiến trình cho giao diện (lần đầu đo 2 lượt cách 200 ms để có % CPU).
pub fn snapshot() -> Vec<ProcRow> {
    let mut sys = SYS.lock().unwrap();
    let kind = ProcessRefreshKind::nothing().with_cpu().with_memory().with_exe(UpdateKind::OnlyIfNotSet);
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    if FIRST_SNAP.swap(false, std::sync::atomic::Ordering::SeqCst) {
        std::thread::sleep(Duration::from_millis(220));
        sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    }
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).max(1) as f32;
    let mut out: Vec<ProcRow> = sys
        .processes()
        .iter()
        .map(|(pid, p)| {
            let name = p
                .exe()
                .and_then(|e| e.file_name())
                .map(|s| s.to_string_lossy().to_string())
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| p.name().to_string_lossy().to_string());
            let (priority, eco) = read_state(pid.as_u32());
            ProcRow { pid: pid.as_u32(), name, cpu: (p.cpu_usage() / cores).max(0.), ram: (p.memory() / 1_048_576) as u32, priority, eco }
        })
        .collect();
    out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.ram.cmp(&a.ram)).then(a.name.cmp(&b.name)));
    out
}

/// Danh sách (pid, tên exe) nhanh bằng Toolhelp — dùng cho luồng theo dõi quy tắc (rẻ, không cấp phát System).
fn toolhelp_procs() -> Vec<(u32, String)> {
    let mut out = Vec::new();
    unsafe {
        let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return out };
        let mut e = PROCESSENTRY32W { dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
        if Process32FirstW(snap, &mut e).is_ok() {
            loop {
                let len = e.szExeFile.iter().position(|&c| c == 0).unwrap_or(e.szExeFile.len());
                let name = String::from_utf16_lossy(&e.szExeFile[..len]);
                if e.th32ProcessID != 0 {
                    out.push((e.th32ProcessID, name));
                }
                if Process32NextW(snap, &mut e).is_err() {
                    break;
                }
            }
        }
        let _ = CloseHandle(snap);
    }
    out
}

/// Luồng nền: phát hiện tiến trình mới khớp quy tắc → tự áp dụng (3 s/lần, chỉ khi có quy tắc).
pub fn spawn_watch() {
    let _ = std::thread::Builder::new().name("synk-procrules".into()).spawn(|| {
        let mut seen: HashSet<u32> = HashSet::new();
        let mut first = true;
        loop {
            std::thread::sleep(Duration::from_secs(3));
            let rules = list_rules();
            if rules.is_empty() {
                // không quét gì khi chưa có quy tắc; quên pid cũ để quy tắc mới không áp lên tiến trình đã chạy
                if !seen.is_empty() || !first {
                    seen.clear();
                    first = true;
                }
                continue;
            }
            let procs = toolhelp_procs();
            let live: HashSet<u32> = procs.iter().map(|(p, _)| *p).collect();
            seen.retain(|p| live.contains(p));
            let map: HashMap<String, Rule> = rules.into_iter().map(|r| (r.exe.clone(), r)).collect();
            for (pid, name) in procs {
                if !seen.insert(pid) {
                    continue;
                }
                if first {
                    continue;
                }
                let key = exe_key(&name);
                if let Some(r) = map.get(&key) {
                    let _ = apply(pid, &r.priority, r.eco);
                }
            }
            first = false;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn khop_quy_tac_theo_ten_exe() {
        let rules = vec![
            Rule { exe: "chrome.exe".into(), priority: "below".into(), eco: Some(true) },
            Rule { exe: "game.exe".into(), priority: "high".into(), eco: Some(false) },
        ];
        assert_eq!(exe_key(r"C:\Program Files\Google\Chrome\Application\CHROME.EXE"), "chrome.exe");
        assert_eq!(match_rule("chrome.exe", &rules).unwrap().priority, "below");
        assert_eq!(match_rule(r"D:\Games\Game.EXE", &rules).unwrap().priority, "high");
        assert!(match_rule("notepad.exe", &rules).is_none());
        assert!(match_rule("", &rules).is_none());
        assert!(prio_value("high").is_some());
        assert!(prio_value("realtime").is_none());
        assert_eq!(prio_key(HIGH_PRIORITY_CLASS.0), "high");
        assert_eq!(prio_key(IDLE_PRIORITY_CLASS.0), "idle");
        assert_eq!(prio_label("below"), "Dưới bình thường");
    }
}
