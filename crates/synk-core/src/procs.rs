//! RAM theo app (bảng chi tiết RAM) — số giống cột "Memory" của Task Manager = Private Working Set
//! (GetProcessMemoryInfo + PROCESS_MEMORY_COUNTERS_EX2, Win 10 22H2 / Win 11 22H2 trở lên). Không đọc được
//! (tiến trình hệ thống, quyền thường) thì dùng Working Set của sysinfo. Gộp theo tên exe như nhóm app của Task Manager.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, Mutex};

use serde::Serialize;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

/// giữ System giữa các lần gọi để % CPU tính được giữa 2 nhịp (giao diện gọi 2 s/lần)
static SYS: LazyLock<Mutex<System>> = LazyLock::new(|| Mutex::new(System::new()));
/// đường dẫn exe → tên hiển thị (FileDescription), đọc 1 lần
static NAMES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Lần refresh đầu tiên sysinfo trả % CPU trung bình từ lúc tiến trình chạy — bỏ để khỏi hiện số ảo.
static FIRST_SAMPLE: AtomicBool = AtomicBool::new(true);

#[derive(Serialize)]
pub struct ProcRow {
    pub pid: u32,
    pub ram: u64,
    pub cpu: f32,
}

#[derive(Serialize)]
pub struct AppRow {
    pub exe: String,
    pub name: String,
    pub ram: u64,
    pub cpu: f32,
    pub count: usize,
    /// số chính xác như Task Manager (false = số Working Set ước lượng, thiếu quyền)
    pub exact: bool,
    pub procs: Vec<ProcRow>,
}

#[derive(Serialize)]
pub struct RamApps {
    pub apps: Vec<AppRow>,
    /// tổng RAM riêng các app (để so với "đang dùng" của cả máy)
    pub total: u64,
}

fn private_ws(pid: u32) -> Option<u64> {
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut c = PROCESS_MEMORY_COUNTERS_EX2 { cb: std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
        let ok = GetProcessMemoryInfo(h, &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS, c.cb).is_ok();
        let _ = CloseHandle(h);
        (ok && c.PrivateWorkingSetSize > 0).then_some(c.PrivateWorkingSetSize as u64)
    }
}

/// Danh sách rút gọn 80 app ngốn RAM nhất (bảng RAM).
pub fn snapshot() -> RamApps {
    snapshot_inner(Some(80))
}

/// Toàn bộ tiến trình đã gộp theo exe — dùng cho Top CPU (tiến trình nhỏ ngốn CPU không bị cắt theo RAM).
pub fn snapshot_all() -> RamApps {
    snapshot_inner(None)
}

fn snapshot_inner(limit: Option<usize>) -> RamApps {
    let mut sys = SYS.lock().unwrap();
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory().with_cpu().with_exe(UpdateKind::OnlyIfNotSet));
    let first = FIRST_SAMPLE.swap(false, Ordering::SeqCst);
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let mut groups: HashMap<String, AppRow> = HashMap::new();
    let mut names = NAMES.lock().unwrap();
    for (pid, p) in sys.processes() {
        let exe = p.name().to_string_lossy().to_string();
        if exe.is_empty() || pid.as_u32() == 0 {
            continue;
        }
        let (ram, exact) = match private_ws(pid.as_u32()) {
            Some(v) => (v, true),
            None => (p.memory(), false),
        };
        let key = exe.to_lowercase();
        let g = groups.entry(key).or_insert_with(|| {
            let name = p
                .exe()
                .map(|e| {
                    let k = e.display().to_string();
                    names.entry(k).or_insert_with(|| crate::util::ver_str(e, "FileDescription").filter(|d| d.len() > 2).unwrap_or_default()).clone()
                })
                .filter(|n| !n.is_empty())
                .unwrap_or_else(|| exe.trim_end_matches(".exe").to_string());
            AppRow { exe: exe.clone(), name, ram: 0, cpu: 0.0, count: 0, exact: true, procs: vec![] }
        });
        let cpu = if first { 0.0 } else { p.cpu_usage() / cores };
        g.ram += ram;
        g.cpu += cpu;
        g.count += 1;
        g.exact &= exact;
        g.procs.push(ProcRow { pid: pid.as_u32(), ram, cpu });
    }
    let mut apps: Vec<AppRow> = groups.into_values().collect();
    for a in &mut apps {
        a.procs.sort_by(|x, y| y.ram.cmp(&x.ram));
    }
    apps.sort_by(|a, b| b.ram.cmp(&a.ram));
    let total = apps.iter().map(|a| a.ram).sum();
    if let Some(n) = limit {
        apps.truncate(n);
    }
    RamApps { apps, total }
}

pub fn ram_apps() -> RamApps {
    crate::util::now(snapshot).unwrap_or(RamApps { apps: vec![], total: 0 })
}
