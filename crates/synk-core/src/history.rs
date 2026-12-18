//! Lịch sử tài nguyên máy (30 ngày): CPU, RAM, ổ đĩa, mạng, GPU (nếu có) + vài tiến trình nặng nhất mỗi mẫu.
//! Mẫu mới ghi mỗi 10 s; dữ liệu cũ được gộp theo bậc (1 phút / 15 phút / 2 giờ) để file nhỏ (~200 KB tối đa).
//! Chỉ ghi file mỗi 60 s (một lần ghi nguyên tử), không ghi mỗi nhịp.
//!
//! Hàm thuần `compact` tách riêng để test không cần đồng hồ/đĩa.

use std::sync::Mutex;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

use crate::metrics;

/// Chu kỳ lấy mẫu (giây).
pub const SAMPLE_SECS: u64 = 10;
/// Giữ 30 ngày.
pub const KEEP_SECS: u64 = 30 * 86_400;
/// Số tiến trình nặng nhất lưu kèm mỗi mẫu.
pub const MAX_TOP: usize = 5;
/// Ghi file mỗi 60 s (6 mẫu).
const FLUSH_SECS: u64 = 60;

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct TopProc {
    pub name: String,
    /// % CPU cả máy (đã chia số luồng)
    pub cpu: f32,
    /// MB working set
    pub ram: u32,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default, PartialEq)]
pub struct Sample {
    /// Unix giây
    pub t: u64,
    pub cpu: f32,
    /// MB đã dùng
    pub ram: u32,
    /// MB/s ghi + đọc của ổ đang theo dõi
    pub disk: f32,
    pub disk_busy: Option<f32>,
    /// Mb/s
    pub net_down: f32,
    pub net_up: f32,
    pub gpu: Option<f32>,
    pub gpu_temp: Option<f32>,
    pub cpu_temp: Option<f32>,
    pub top: Vec<TopProc>,
}

static DATA: Mutex<Option<Vec<Sample>>> = Mutex::new(None);

pub fn data_path() -> std::path::PathBuf {
    crate::settings::settings_file().with_file_name("history.json")
}

fn now_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

/// Bề rộng gom mẫu theo tuổi (giây). `None` = quá 30 ngày → bỏ. `Some(0)` = giữ nguyên mẫu 10 s.
pub fn step_for_age(age: u64) -> Option<u64> {
    if age > KEEP_SECS {
        None
    } else if age <= 3_600 {
        Some(0)
    } else if age <= 86_400 {
        Some(60)
    } else if age <= 7 * 86_400 {
        Some(900)
    } else {
        Some(7_200)
    }
}

#[derive(Default)]
struct Acc {
    n: u32,
    t: u64,
    cpu: f64,
    ram: f64,
    disk: f64,
    busy: (f64, u32),
    nd: f64,
    nu: f64,
    gpu: (f64, u32),
    gpu_t: (f64, u32),
    cpu_t: (f64, u32),
    top: std::collections::HashMap<String, (f64, f64, u32)>,
}

impl Acc {
    fn push(&mut self, s: &Sample) {
        self.n += 1;
        self.t += s.t;
        self.cpu += s.cpu as f64;
        self.ram += s.ram as f64;
        self.disk += s.disk as f64;
        self.nd += s.net_down as f64;
        self.nu += s.net_up as f64;
        fn add(a: &mut (f64, u32), v: Option<f32>) {
            if let Some(v) = v {
                a.0 += v as f64;
                a.1 += 1;
            }
        }
        add(&mut self.busy, s.disk_busy);
        add(&mut self.gpu, s.gpu);
        add(&mut self.gpu_t, s.gpu_temp);
        add(&mut self.cpu_t, s.cpu_temp);
        for p in &s.top {
            let e = self.top.entry(p.name.clone()).or_insert((0., 0., 0));
            e.0 += p.cpu as f64;
            e.1 += p.ram as f64;
            e.2 += 1;
        }
    }
    fn finish(self) -> Sample {
        let n = self.n.max(1) as f64;
        let avg = |(sum, cnt): (f64, u32)| if cnt > 0 { Some((sum / cnt as f64) as f32) } else { None };
        let mut top: Vec<TopProc> = self
            .top
            .into_iter()
            .map(|(name, (cpu, ram, cnt))| TopProc { name, cpu: (cpu / cnt as f64) as f32, ram: (ram / cnt as f64).round() as u32 })
            .collect();
        top.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.ram.cmp(&a.ram)).then(a.name.cmp(&b.name)));
        top.truncate(MAX_TOP);
        Sample {
            t: (self.t as f64 / n).round() as u64,
            cpu: (self.cpu / n) as f32,
            ram: (self.ram / n).round() as u32,
            disk: (self.disk / n) as f32,
            disk_busy: avg(self.busy),
            net_down: (self.nd / n) as f32,
            net_up: (self.nu / n) as f32,
            gpu: avg(self.gpu),
            gpu_temp: avg(self.gpu_t),
            cpu_temp: avg(self.cpu_t),
            top,
        }
    }
}

/// Gom mẫu cũ và bỏ mẫu quá 30 ngày. Hàm thuần (không đọc đĩa/đồng hồ).
pub fn compact(mut samples: Vec<Sample>, now: u64) -> Vec<Sample> {
    samples.sort_by_key(|s| s.t);
    let mut out: Vec<Sample> = Vec::with_capacity(samples.len());
    let mut cur: Option<((u64, u64), Acc)> = None;
    let flush = |cur: &mut Option<((u64, u64), Acc)>, out: &mut Vec<Sample>| {
        if let Some((_, a)) = cur.take() {
            out.push(a.finish());
        }
    };
    for s in samples {
        let age = now.saturating_sub(s.t);
        let Some(step) = step_for_age(age) else { continue };
        if step == 0 {
            flush(&mut cur, &mut out);
            out.push(s);
            continue;
        }
        let key = (step, s.t / step);
        if cur.as_ref().is_some_and(|(k, _)| *k == key) {
            if let Some((_, acc)) = cur.as_mut() {
                acc.push(&s);
            }
        } else {
            flush(&mut cur, &mut out);
            let mut acc = Acc::default();
            acc.push(&s);
            cur = Some((key, acc));
        }
    }
    flush(&mut cur, &mut out);
    out
}

fn load_from(p: &std::path::Path) -> Vec<Sample> {
    std::fs::read_to_string(p)
        .ok()
        .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default()
}

fn save_to(p: &std::path::Path, v: &[Sample]) {
    if let Some(d) = p.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = p.with_extension("json.tmp");
    if let Ok(txt) = serde_json::to_string(v) {
        if std::fs::write(&tmp, txt).is_ok() {
            let _ = std::fs::rename(&tmp, p);
        }
    }
}

fn load_file() -> Vec<Sample> {
    load_from(&data_path())
}

fn save_file(v: &[Sample]) {
    save_to(&data_path(), v);
}

fn with_data<R>(f: impl FnOnce(&mut Vec<Sample>) -> R) -> R {
    let mut g = DATA.lock().unwrap();
    let d = g.get_or_insert_with(|| {
        let now = now_secs();
        compact(load_file(), now)
    });
    f(d)
}

/// Thêm 1 mẫu; giữ tối đa trong RAM ~ 3.500 mẫu (đã gom theo [`compact`]).
pub fn record(s: Sample) {
    with_data(|d| {
        d.push(s);
        if d.len() > 8_000 {
            let now = now_secs();
            *d = compact(std::mem::take(d), now);
        }
    });
}

/// Ghi xuống đĩa: gom mẫu cũ + bỏ quá 30 ngày rồi ghi nguyên tử.
pub fn flush() {
    let now = now_secs();
    let snapshot = with_data(|d| {
        *d = compact(std::mem::take(d), now);
        d.clone()
    });
    save_file(&snapshot);
}

/// Toàn bộ mẫu đã lưu (lọc bỏ phần quá 30 ngày).
pub fn all() -> Vec<Sample> {
    let now = now_secs();
    with_data(|d| compact(d.clone(), now))
}

/// Mẫu trong `secs` giây gần nhất, cũ → mới.
pub fn range(secs: u64) -> Vec<Sample> {
    let now = now_secs();
    let from = now.saturating_sub(secs);
    with_data(|d| d.iter().filter(|s| s.t >= from).cloned().collect())
}

fn sample_now(m: &metrics::Live, sys: &mut System, cores: f32) -> Sample {
    let kind = ProcessRefreshKind::nothing().with_cpu().with_memory().with_exe(UpdateKind::OnlyIfNotSet);
    sys.refresh_processes_specifics(ProcessesToUpdate::All, true, kind);
    const SKIP: &[&str] = &["system idle process", "system", "registry", "memory compression", "secure system", "s.ynk.exe"];
    let mut top: Vec<TopProc> = sys
        .processes()
        .iter()
        .filter_map(|(_, p)| {
            let name = p.name().to_string_lossy().trim().to_string();
            if name.is_empty() || SKIP.contains(&name.to_ascii_lowercase().as_str()) {
                return None;
            }
            Some(TopProc { name, cpu: (p.cpu_usage() / cores).max(0.), ram: (p.memory() / 1_048_576) as u32 })
        })
        .collect();
    top.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.ram.cmp(&a.ram)).then(a.name.cmp(&b.name)));
    top.truncate(MAX_TOP);
    Sample {
        t: now_secs(),
        cpu: m.cpu,
        ram: (m.ram_used / 1_048_576) as u32,
        disk: ((m.disk_write + m.disk_read) / 1e6) as f32,
        disk_busy: m.disk_busy,
        net_down: (m.net_down / 1e6) as f32,
        net_up: (m.net_up / 1e6) as f32,
        gpu: m.gpu,
        gpu_temp: m.gpu_temp,
        cpu_temp: m.cpu_temp,
        top,
    }
}

/// Luồng nền: cứ 10 s lấy 1 mẫu, mỗi 60 s ghi file.
pub fn spawn() {
    let _ = std::thread::Builder::new().name("synk-history".into()).spawn(|| {
        let mut sys = System::new();
        let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).max(1) as f32;
        let mut last_flush = Instant::now();
        loop {
            std::thread::sleep(Duration::from_secs(SAMPLE_SECS));
            let Some(live) = metrics::live() else { continue };
            let s = sample_now(&live, &mut sys, cores);
            record(s);
            if last_flush.elapsed() >= Duration::from_secs(FLUSH_SECS) {
                flush();
                last_flush = Instant::now();
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(t: u64, cpu: f32, top: Vec<TopProc>) -> Sample {
        Sample {
            t,
            cpu,
            ram: 1000,
            disk: 2.,
            disk_busy: Some(10.),
            net_down: 1.,
            net_up: 0.5,
            gpu: Some(20.),
            gpu_temp: None,
            cpu_temp: Some(50.),
            top,
        }
    }

    #[test]
    fn buoc_theo_tuoi() {
        assert_eq!(step_for_age(10), Some(0));
        assert_eq!(step_for_age(3600), Some(0));
        assert_eq!(step_for_age(3601), Some(60));
        assert_eq!(step_for_age(86_400), Some(60));
        assert_eq!(step_for_age(86_401), Some(900));
        assert_eq!(step_for_age(7 * 86_400), Some(900));
        assert_eq!(step_for_age(7 * 86_400 + 1), Some(7_200));
        assert_eq!(step_for_age(KEEP_SECS + 1), None);
    }

    #[test]
    fn gom_mau_cu_va_bo_qua_han() {
        let now = 100 * 86_400u64;
        let mut v = vec![];
        // 3 mẫu trong cùng 1 phút, cách 10 s, đã 2 giờ (bậc 1 phút)
        for (i, cpu) in [10., 20., 30.].iter().enumerate() {
            v.push(s(now - 2 * 3600 + i as u64 * 10, *cpu, vec![TopProc { name: "a.exe".into(), cpu: 5., ram: 100 }]));
        }
        // 2 mẫu trong 1 giờ (giữ nguyên)
        v.push(s(now - 600, 40., vec![]));
        v.push(s(now - 590, 50., vec![]));
        // quá 30 ngày
        v.push(s(now - KEEP_SECS - 5, 99., vec![]));
        let out = compact(v, now);
        assert_eq!(out.len(), 3);
        // mẫu gộp
        assert_eq!(out[0].cpu, 20.);
        assert!(out[0].disk_busy == Some(10.));
        assert!(out[0].cpu_temp == Some(50.));
        assert_eq!(out[0].top[0].name, "a.exe");
        assert_eq!(out[0].top[0].cpu, 5.);
        assert_eq!(out[0].t, now - 2 * 3600 + 10);
        // mẫu mới giữ nguyên
        assert_eq!(out[1].cpu, 40.);
        assert_eq!(out[2].cpu, 50.);
    }

    #[test]
    fn gom_top_theo_ten() {
        let now = 10 * 86_400u64;
        let t0 = now - 2 * 86_400; // 2 ngày → bậc 15 phút
        let v = vec![
            s(t0, 10., vec![TopProc { name: "a.exe".into(), cpu: 10., ram: 100 }, TopProc { name: "b.exe".into(), cpu: 5., ram: 500 }]),
            s(t0 + 10, 30., vec![TopProc { name: "a.exe".into(), cpu: 30., ram: 300 }, TopProc { name: "c.exe".into(), cpu: 20., ram: 50 }]),
        ];
        let out = compact(v, now);
        assert_eq!(out.len(), 1);
        let o = &out[0];
        assert_eq!(o.cpu, 20.);
        assert_eq!(o.top.len(), 3);
        assert_eq!(o.top[0].name, "a.exe");
        assert_eq!(o.top[0].cpu, 20.);
        assert_eq!(o.top[0].ram, 200);
        assert_eq!(o.top.iter().find(|p| p.name == "b.exe").unwrap().ram, 500);
    }

    #[test]
    fn roundtrip_json() {
        let v = vec![s(1000, 12.5, vec![TopProc { name: "x".into(), cpu: 1.5, ram: 42 }])];
        let txt = serde_json::to_string(&v).unwrap();
        let parsed: Vec<Sample> = serde_json::from_str(&txt).unwrap();
        assert_eq!(parsed, v);
    }

    #[test]
    fn luu_va_doc_file() {
        let p = std::env::temp_dir().join(format!("synk-history-test-{}.json", std::process::id()));
        let v = vec![s(1000, 12.5, vec![TopProc { name: "x".into(), cpu: 1.5, ram: 42 }]), s(1010, 13.5, vec![])];
        save_to(&p, &v);
        assert_eq!(load_from(&p), v);
        // hỏng/thiếu → rỗng, không panic
        std::fs::write(&p, "{hỏng").unwrap();
        assert!(load_from(&p).is_empty());
        let _ = std::fs::remove_file(&p);
    }
}
