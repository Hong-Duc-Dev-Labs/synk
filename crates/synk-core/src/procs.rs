//! RAM theo app (bảng chi tiết RAM) — số giống cột "Memory" của Task Manager = Private Working Set
//! (GetProcessMemoryInfo + PROCESS_MEMORY_COUNTERS_EX2, Win 10 22H2 / Win 11 22H2 trở lên). Không đọc được
//! (tiến trình hệ thống, quyền thường) thì dùng Working Set của sysinfo. Gộp theo tên exe như nhóm app của Task Manager.

use std::collections::HashMap;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use serde::Serialize;
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
use windows::Win32::Foundation::CloseHandle;
use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX2};
use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

/// giữ System giữa các lần gọi để % CPU tính được giữa 2 nhịp (giao diện gọi 2 s/lần)
static SYS: LazyLock<Mutex<System>> = LazyLock::new(|| Mutex::new(System::new()));
/// đường dẫn exe → tên hiển thị (FileDescription), đọc 1 lần
static NAMES: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(|| Mutex::new(HashMap::new()));
/// Thời điểm lần refresh trước: sysinfo trả % CPU trung bình cả khoảng cách, nên cách >2 s là mẫu mồi (bỏ).
static LAST_SAMPLE: LazyLock<Mutex<Option<Instant>>> = LazyLock::new(|| Mutex::new(None));
/// Cache snapshot_all ≤ 500 ms để nhiều nguồn gọi gần nhau không lấy mẫu CPU chồng nhau.
static ALL_CACHE: LazyLock<Mutex<Option<(Instant, RamApps)>>> = LazyLock::new(|| Mutex::new(None));

#[derive(Serialize, Clone)]
pub struct ProcRow {
    pub pid: u32,
    pub ram: u64,
    pub cpu: f32,
}

#[derive(Serialize, Clone)]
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

#[derive(Serialize, Clone)]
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
    let mut cache = ALL_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((at, data)) = cache.as_ref() {
        if at.elapsed() < Duration::from_millis(500) {
            return data.clone();
        }
    }
    let data = snapshot_inner(None);
    *cache = Some((Instant::now(), data.clone()));
    data
}

fn sample_is_prime(prev: Option<Instant>, now: Instant) -> bool {
    prev.is_none_or(|t| now.saturating_duration_since(t) > Duration::from_secs(2))
}

fn snapshot_inner(limit: Option<usize>) -> RamApps {
    let mut sys = SYS.lock().unwrap_or_else(|e| e.into_inner());
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, ProcessRefreshKind::nothing().with_memory().with_cpu().with_exe(UpdateKind::OnlyIfNotSet));
    let now = Instant::now();
    let first = {
        let mut g = LAST_SAMPLE.lock().unwrap_or_else(|e| e.into_inner());
        let p = sample_is_prime(*g, now);
        *g = Some(now);
        p
    };
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f32;
    let mut groups: HashMap<String, AppRow> = HashMap::new();
    let mut names = NAMES.lock().unwrap_or_else(|e| e.into_inner());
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

#[cfg(test)]
mod tests {
    use super::sample_is_prime;
    use std::time::{Duration, Instant};

    #[test]
    fn cpu_sample_is_prime_when_first_or_gap_over_two_seconds() {
        let t0 = Instant::now();
        assert!(sample_is_prime(None, t0));
        assert!(sample_is_prime(Some(t0), t0 + Duration::from_millis(2001)));
        assert!(!sample_is_prime(Some(t0), t0 + Duration::from_millis(1500)));
    }
}
