//! Số liệu thật gửi cho giao diện: event `metrics` mỗi 0,5 s (khớp nhịp biểu đồ của demo, TICK_SEC = 0,5).
//! CPU từng luồng + RAM + mạng (sysinfo), GPU NVIDIA (NVML), tốc độ ổ + đệm chưa ghi + bộ nhớ chờ ghi (PDH).
//! Nhiệt CPU đọc từ cảm biến sysinfo khi máy có; nhiệt SSD lấy từ NVMe SMART (drive_stats); RAM/chipset không có API chuẩn Windows → null.

use std::collections::VecDeque;
use std::sync::{LazyLock, Mutex};
use std::time::{Duration, Instant};

use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
use nvml_wrapper::Nvml;
use serde::Serialize;
use sysinfo::{Components, CpuRefreshKind, MemoryRefreshKind, Networks, RefreshKind, System};
use windows::core::PCWSTR;
use windows::Win32::System::Performance::*;

use crate::cpuinfo::{self, Core};
use crate::drive_stats::{self, SmartInfo};
use crate::drives::{self, Drive};
use crate::util::wide;

pub const TICK: Duration = Duration::from_millis(500);

#[derive(Serialize, Clone)]
pub struct Static {
    pub cpu_name: String,
    pub threads: usize,
    pub cores: Vec<Core>,
    pub cpu_mhz: u64,
    pub ram_total: u64,
    pub gpu_name: Option<String>,
    pub vram_total: Option<u64>,
    pub host: String,
    pub tick_ms: u64,
}

#[derive(Serialize, Clone)]
pub struct Gpu {
    pub util: u32,
    pub mem_util: u32,
    pub enc: u32,
    pub dec: u32,
    pub temp: Option<u32>,
    pub vram_used: u64,
    pub power_w: Option<f64>,
    pub clock_mhz: Option<u32>,
    pub fan: Option<u32>,
}

#[derive(Serialize, Clone, Default)]
pub struct DriveStat {
    pub letter: char,
    pub write: f64,
    pub read: f64,
    pub busy: Option<f64>,
}

#[derive(Serialize, Clone)]
pub struct Metrics {
    pub cpu: f32,
    pub threads: Vec<f32>,
    pub ram_used: u64,
    /// byte: trang đã sửa chờ ghi xuống ổ (Memory\Modified Page List Bytes)
    pub ram_modified: Option<f64>,
    /// byte: cache Windows dùng lại được (Standby)
    pub ram_standby: Option<f64>,
    pub gpu: Option<Gpu>,
    /// bit/s của card mạng chính
    pub net_down: f64,
    pub net_up: f64,
    pub net_name: String,
    /// ổ đang theo dõi (ổ USB đầu tiên)
    pub target: Option<char>,
    /// byte/s
    pub write: f64,
    pub read: f64,
    /// % bận của ổ (100 − % Idle Time)
    pub busy: Option<f64>,
    /// byte: dữ liệu ghi còn nằm trong cache Windows (Cache\Dirty Pages × 4 KB, toàn máy)
    pub dirty: Option<f64>,
    pub drives: Vec<Drive>,
    /// tốc độ / độ bận của từng ổ USB đang theo dõi
    pub drive_stats: Vec<DriveStat>,
    /// nhiệt độ CPU (nếu máy có cảm biến sysinfo)
    pub cpu_temp: Option<f32>,
    /// nhiệt SSD của ổ đang theo dõi (NVMe SMART) — Trang chủ / khay
    pub ssd_temp: Option<f32>,
    /// nhiệt SSD ổ hệ thống — chỉ cho widget "Nhiệt độ" của Spotlight
    pub sys_ssd_temp: Option<f32>,
    /// SMART của ổ đang theo dõi (nếu đọc được)
    pub smart: Option<SmartInfo>,
}

pub fn static_info() -> Static {
    let mut s = System::new_with_specifics(
        RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing().with_frequency()).with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    s.refresh_memory();
    let cpus = s.cpus();
    let (gpu_name, vram_total) = Nvml::init()
        .ok()
        .and_then(|n| {
            let d = n.device_by_index(0).ok()?;
            Some((d.name().ok(), d.memory_info().ok().map(|m| m.total)))
        })
        .unwrap_or((None, None));
    Static {
        cpu_name: cpus.first().map(|c| c.brand().trim().to_string()).unwrap_or_default(),
        threads: cpus.len(),
        cores: cpuinfo::cores(),
        cpu_mhz: cpus.first().map(|c| c.frequency()).unwrap_or(0),
        ram_total: s.total_memory(),
        gpu_name,
        vram_total,
        host: System::host_name().unwrap_or_default(),
        tick_ms: TICK.as_millis() as u64,
    }
}

/* ---------------- PDH: bộ đếm hiệu năng của Windows ---------------- */
struct Pdh {
    q: PDH_HQUERY,
    c: Vec<(String, Option<PDH_HCOUNTER>)>,
}
impl Pdh {
    fn new(targets: &[char]) -> Self {
        let mut paths: Vec<String> = vec![
            r"\Cache\Dirty Pages".into(),
            r"\Memory\Modified Page List Bytes".into(),
            r"\Memory\Standby Cache Normal Priority Bytes".into(),
            r"\Memory\Standby Cache Reserve Bytes".into(),
            r"\Memory\Standby Cache Core Bytes".into(),
            r"\Thermal Zone Information(*)\Temperature".into(),
        ];
        for &l in targets {
            paths.push(format!(r"\LogicalDisk({l}:)\Disk Write Bytes/sec"));
            paths.push(format!(r"\LogicalDisk({l}:)\Disk Read Bytes/sec"));
            paths.push(format!(r"\LogicalDisk({l}:)\% Idle Time"));
        }
        let mut q = PDH_HQUERY::default();
        let mut c = vec![];
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut q) != 0 {
                return Pdh { q: PDH_HQUERY::default(), c };
            }
            for p in paths {
                let mut h = PDH_HCOUNTER::default();
                let w = wide(&p);
                let ok = PdhAddEnglishCounterW(q, PCWSTR(w.as_ptr()), 0, &mut h) == 0;
                c.push((p, ok.then_some(h)));
            }
            PdhCollectQueryData(q);
        }
        Pdh { q, c }
    }
    fn collect(&self) {
        if !self.q.is_invalid() {
            unsafe {
                PdhCollectQueryData(self.q);
            }
        }
    }
    /// giá trị của bộ đếm có đường dẫn kết thúc bằng `tail`
    fn get(&self, tail: &str) -> Option<f64> {
        let h = self.c.iter().find(|(p, _)| p.ends_with(tail))?.1?;
        Self::val(h)
    }
    fn get_exact(&self, path: &str) -> Option<f64> {
        let h = self.c.iter().find(|(p, _)| p == path)?.1?;
        Self::val(h)
    }
    fn val(h: PDH_HCOUNTER) -> Option<f64> {
        let mut v = PDH_FMT_COUNTERVALUE::default();
        unsafe { (PdhGetFormattedCounterValue(h, PDH_FMT_DOUBLE, None, &mut v) == 0).then(|| v.Anonymous.doubleValue) }
    }
    fn array(&self, path: &str) -> Vec<(String, f64)> {
        let Some(h) = self.c.iter().find(|(p, _)| p == path).and_then(|(_, h)| *h) else { return vec![] };
        let mut size = 0u32;
        let mut count = 0u32;
        let r = unsafe { PdhGetFormattedCounterArrayW(h, PDH_FMT_DOUBLE, &mut size, &mut count, None) };
        if r != 0x800007D2 && r != 0 {
            return vec![];
        }
        if size == 0 {
            return vec![];
        }
        let mut buf = vec![0u64; (size as usize + 7) / 8];
        let r = unsafe { PdhGetFormattedCounterArrayW(h, PDH_FMT_DOUBLE, &mut size, &mut count, Some(buf.as_mut_ptr() as *mut PDH_FMT_COUNTERVALUE_ITEM_W)) };
        if r != 0 {
            return vec![];
        }
        let items = unsafe { std::slice::from_raw_parts(buf.as_ptr() as *const PDH_FMT_COUNTERVALUE_ITEM_W, count as usize) };
        items
            .iter()
            .filter_map(|it| {
                if it.FmtValue.CStatus != 0 {
                    return None;
                }
                let name = unsafe { it.szName.to_string() }.unwrap_or_default();
                let val = unsafe { it.FmtValue.Anonymous.doubleValue };
                Some((name, val))
            })
            .collect()
    }
}
impl Drop for Pdh {
    fn drop(&mut self) {
        if !self.q.is_invalid() {
            unsafe {
                let _ = PdhCloseQuery(self.q);
            }
        }
    }
}

fn gpu_now(n: &Nvml) -> Option<Gpu> {
    let d = n.device_by_index(0).ok()?;
    let u = d.utilization_rates().ok()?;
    Some(Gpu {
        util: u.gpu,
        mem_util: u.memory,
        enc: d.encoder_utilization().map(|x| x.utilization).unwrap_or(0),
        dec: d.decoder_utilization().map(|x| x.utilization).unwrap_or(0),
        temp: d.temperature(TemperatureSensor::Gpu).ok(),
        vram_used: d.memory_info().map(|m| m.used).unwrap_or(0),
        power_w: d.power_usage().ok().map(|p| p as f64 / 1000.0),
        clock_mhz: d.clock_info(Clock::Graphics).ok(),
        fan: d.fan_speed(0).ok(),
    })
}

/// 60 nhịp gần nhất (30 s): cửa sổ mới tạo lại (sau khi bị huỷ để tiết kiệm RAM) vẽ đồ thị ngay, không trống.
static HIST: LazyLock<Mutex<VecDeque<Metrics>>> = LazyLock::new(|| Mutex::new(VecDeque::with_capacity(60)));

pub fn metrics_history() -> Vec<Metrics> {
    HIST.lock().unwrap().iter().cloned().collect()
}

/// Nhịp số liệu mới nhất (cho widget Spotlight — không sao toàn bộ lịch sử).
pub fn latest() -> Option<Metrics> {
    HIST.lock().unwrap().back().cloned()
}

/// Tổng RAM (byte) — đọc 1 lần, rẻ hơn `static_info()`.
pub fn ram_total() -> u64 {
    static RAM_TOTAL: LazyLock<u64> = LazyLock::new(|| {
        let mut s = System::new_with_specifics(RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()));
        s.refresh_memory();
        s.total_memory()
    });
    *RAM_TOTAL
}

/// Bản rút gọn của nhịp mới nhất (không cấp phát) cho luồng lịch sử tài nguyên.
#[derive(Clone, Copy, Default)]
pub struct Live {
    pub cpu: f32,
    pub ram_used: u64,
    pub disk_write: f64,
    pub disk_read: f64,
    pub disk_busy: Option<f32>,
    pub net_down: f64,
    pub net_up: f64,
    pub gpu: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub cpu_temp: Option<f32>,
}
static LIVE: Mutex<Option<Live>> = Mutex::new(None);

/// Nhịp gần nhất đã đo; `None` trước nhịp đầu tiên.
pub fn live() -> Option<Live> {
    *LIVE.lock().unwrap()
}

static THREADS: Mutex<Vec<f32>> = Mutex::new(Vec::new());

/// % từng luồng CPU ở nhịp gần nhất (cho trang Phần cứng).
pub fn threads() -> Vec<f32> {
    THREADS.lock().unwrap().clone()
}

pub fn spawn() {
    std::thread::Builder::new()
        .name("synk-metrics".into())
        .spawn(move || run())
        .expect("không tạo được luồng số liệu");
    // SMART/health của ổ đọc riêng mỗi 60 s (NVMe log có thể chậm vài chục ms)
    let _ = std::thread::Builder::new().name("synk-smart".into()).spawn(move || loop {
        if !crate::eject::PAUSE.load(std::sync::atomic::Ordering::SeqCst) {
            for d in drives::list() {
                let key = drive_stats::drive_key(&d);
                drive_stats::refresh_smart(d.letter, &key);
            }
            drive_stats::flush();
        }
        std::thread::sleep(Duration::from_secs(60));
    });
}

fn thermal_to_c(v: f64) -> Option<f32> {
    if !v.is_finite() || v <= 0. {
        return None;
    }
    let c = if v > 2000. {
        v / 10. - 273.15 // deci-Kelvin (Thermal Zone của Windows)
    } else if v > 150. {
        v - 273.15
    } else {
        v
    };
    (c > -20. && c < 130.).then_some(c as f32)
}

/// Nhiệt CPU: cảm biến sysinfo thật (bỏ "Computer" — vùng nhiệt ACPI cần admin và thường hằng số),
/// không có thì lấy Thermal Zone PDH (ước lượng, có thể không khớp die CPU).
fn cpu_temp_now(c: &Components, pdh: &Pdh) -> Option<f32> {
    let mut best: Option<f32> = None;
    for x in c.iter() {
        let l = x.label().to_ascii_lowercase();
        if l.contains("gpu") || l.contains("nvme") || l.contains("ssd") || l.contains("composite") || l.contains("acpitz") || l.contains("computer") {
            continue;
        }
        if ["cpu", "core", "package", "k10temp", "tctl", "coretemp"].iter().any(|k| l.contains(k)) {
            if let Some(t) = x.temperature() {
                if t.is_finite() && t > 0.0 && t < 130.0 {
                    best = Some(best.map_or(t, |b| b.max(t)));
                }
            }
        }
    }
    if best.is_some() {
        return best;
    }
    let vals: Vec<f32> = pdh.array(r"\Thermal Zone Information(*)\Temperature").into_iter().filter_map(|(_, v)| thermal_to_c(v)).collect();
    vals.into_iter().reduce(f32::max)
}

fn usb_letters(list: &[Drive]) -> Vec<char> {
    let mut v: Vec<char> = list.iter().filter(|d| d.usb && d.total > 0).map(|d| d.letter).collect();
    v.sort_unstable();
    v
}

fn run() {
    let mut sys = System::new_with_specifics(
        RefreshKind::nothing().with_cpu(CpuRefreshKind::nothing().with_cpu_usage()).with_memory(MemoryRefreshKind::nothing().with_ram()),
    );
    let mut nets = Networks::new_with_refreshed_list();
    let nvml = Nvml::init().ok();

    let mut comps = Components::new_with_refreshed_list();
    let mut mask = drives::mask();
    let mut list = drives::list();
    let mut tracked = usb_letters(&list);
    let mut target = drives::pick_target(&list);
    let mut pdh = Pdh::new(&tracked);
    crate::fonts::on_target(target); // 0.9 font đi theo ổ: có ổ sẵn lúc mở app → nạp
    let (mut t_target, mut t_all) = (Instant::now(), Instant::now());
    let mut t_comps = Instant::now();
    let mut last_flush = Instant::now();
    // vừa cắm: chữ ổ hiện trước, dung lượng / serial đọc được sau → đọc lại mỗi giây tới lúc này
    let mut settle = Instant::now();
    let mut last = Instant::now();
    let dump = std::env::var_os("SYNK_DUMP").is_some();
    if dump {
        println!("{}", serde_json::to_string(&static_info()).unwrap_or_default());
    }

    loop {
        std::thread::sleep(TICK);
        let dt = last.elapsed().as_secs_f64().max(0.05);
        last = Instant::now();

        // ổ: cắm/rút → đọc lại hết; ổ đang theo dõi cập nhật dung lượng mỗi 5 s; ổ khác mỗi 60 s (không đánh thức HDD liên tục)
        let m = drives::mask();
        let paused = crate::eject::PAUSE.load(std::sync::atomic::Ordering::SeqCst); // đang tháo: không mở ổ
        if paused {
        } else if m != mask || t_all.elapsed() > Duration::from_secs(60) || (Instant::now() < settle && t_all.elapsed() > Duration::from_secs(1)) {
            if m != mask {
                settle = Instant::now() + Duration::from_secs(8);
            }
            mask = m;
            list = drives::list();
            t_all = Instant::now();
            t_target = Instant::now();
        } else if t_target.elapsed() > Duration::from_secs(5) {
            if let Some(l) = target {
                if let (Some(mut fresh), Some(slot)) = (drives::info(l), list.iter_mut().find(|d| d.letter == l)) {
                    fresh.policy = slot.policy;
                    *slot = fresh;
                }
            }
            t_target = Instant::now();
        }
        if !paused {
            crate::eject::on_drives(&list);
        }
        let want_stats = usb_letters(&list);
        if want_stats != tracked {
            tracked = want_stats;
            pdh = Pdh::new(&tracked);
        }
        let want = drives::pick_target(&list);
        if want != target {
            target = want;
            crate::fonts::on_target(target);
        }

        sys.refresh_cpu_usage();
        sys.refresh_memory_specifics(MemoryRefreshKind::nothing().with_ram());
        nets.refresh(true);
        pdh.collect();
        if t_comps.elapsed() > Duration::from_secs(2) {
            comps.refresh(false);
            t_comps = Instant::now();
        }

        // card mạng chính = card đã nhận nhiều dữ liệu nhất từ lúc bật máy
        let (net_name, net_down, net_up) = nets
            .iter()
            .max_by_key(|(_, n)| n.total_received())
            .map(|(name, n)| (name.clone(), n.received() as f64 * 8.0 / dt, n.transmitted() as f64 * 8.0 / dt))
            .unwrap_or_default();

        let standby = ["Normal Priority Bytes", "Reserve Bytes", "Core Bytes"]
            .iter()
            .map(|t| pdh.get(t))
            .try_fold(0.0, |a, v| v.map(|x| a + x));

        let stats: Vec<DriveStat> = tracked
            .iter()
            .map(|&l| {
                let wpath = format!(r"\LogicalDisk({l}:)\Disk Write Bytes/sec");
                let rpath = format!(r"\LogicalDisk({l}:)\Disk Read Bytes/sec");
                let ipath = format!(r"\LogicalDisk({l}:)\% Idle Time");
                DriveStat {
                    letter: l,
                    write: pdh.get_exact(&wpath).unwrap_or(0.0),
                    read: pdh.get_exact(&rpath).unwrap_or(0.0),
                    busy: pdh.get_exact(&ipath).map(|i| (100.0 - i).clamp(0.0, 100.0)),
                }
            })
            .collect();
        // cộng dồn lịch sử ghi/đọc theo ngày cho từng ổ USB đang cắm
        for st in &stats {
            if let Some(d) = list.iter().find(|d| d.letter == st.letter) {
                let key = drive_stats::drive_key(d);
                if !key.is_empty() {
                    let name = [d.product.as_str(), d.label.as_str()].into_iter().find(|s| !s.is_empty()).unwrap_or("Ổ USB");
                    drive_stats::record_io(&key, name, (st.write.max(0.0) * dt) as u64, (st.read.max(0.0) * dt) as u64);
                }
            }
        }
        if last_flush.elapsed() > Duration::from_secs(15) {
            drive_stats::flush_if_dirty();
            last_flush = Instant::now();
        }
        let tstat = stats.iter().find(|s| Some(s.letter) == target);
        let target_serial = target.and_then(|l| list.iter().find(|d| d.letter == l)).map(drive_stats::drive_key).unwrap_or_default();
        let smart = (!target_serial.is_empty()).then(|| drive_stats::smart(&target_serial)).flatten();
        // widget "SSD": nhiệt ổ hệ thống (không phải ổ USB đang theo dõi) — tách riêng khỏi ssd_temp
        let sys_serial = list.iter().find(|d| d.system).map(drive_stats::drive_key).unwrap_or_default();
        let sys_smart = (!sys_serial.is_empty()).then(|| drive_stats::smart(&sys_serial)).flatten();
        let metrics = Metrics {
            cpu: sys.global_cpu_usage(),
            threads: sys.cpus().iter().map(|c| c.cpu_usage()).collect(),
            ram_used: sys.used_memory(),
            ram_modified: pdh.get("Modified Page List Bytes"),
            ram_standby: standby,
            gpu: nvml.as_ref().and_then(gpu_now),
            net_down,
            net_up,
            net_name,
            target,
            write: tstat.map(|s| s.write).unwrap_or(0.0),
            read: tstat.map(|s| s.read).unwrap_or(0.0),
            busy: tstat.and_then(|s| s.busy),
            dirty: pdh.get("Dirty Pages").map(|p| p * 4096.0),
            drives: list.clone(),
            drive_stats: stats,
            cpu_temp: cpu_temp_now(&comps, &pdh),
            ssd_temp: smart.as_ref().and_then(|s| s.temp_c).map(|t| t as f32),
            sys_ssd_temp: sys_smart.as_ref().and_then(|s| s.temp_c).map(|t| t as f32),
            smart,
        };
        // SYNK_DUMP=1: in số liệu ra console để kiểm tra (chỉ bản dev, bản thật không có console)
        if dump {
            println!("{}", serde_json::to_string(&metrics).unwrap_or_default());
        }
        {
            let mut h = HIST.lock().unwrap();
            if h.len() >= 60 {
                h.pop_front();
            }
            h.push_back(metrics.clone());
        }
        *THREADS.lock().unwrap() = metrics.threads.clone();
        *LIVE.lock().unwrap() = Some(Live {
            cpu: metrics.cpu,
            ram_used: metrics.ram_used,
            disk_write: metrics.write,
            disk_read: metrics.read,
            disk_busy: metrics.busy.map(|b| b as f32),
            net_down: metrics.net_down,
            net_up: metrics.net_up,
            gpu: metrics.gpu.as_ref().map(|g| g.util as f32),
            gpu_temp: metrics.gpu.as_ref().and_then(|g| g.temp).map(|t| t as f32),
            cpu_temp: metrics.cpu_temp,
        });
        crate::sink::emit(crate::sink::Event::Metrics(metrics));
    }
}
