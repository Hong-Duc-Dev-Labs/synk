//! Thông số phần cứng chi tiết (trang Hiệu năng / Phần cứng): CPU, RAM, SSD/ổ đĩa, GPU, mạng.
//! Chỉ gọi khi trang đang mở (không đo nền). Nguồn: sysinfo, PDH (bộ đếm hiệu năng Windows),
//! SMBIOS (RAM), DXGI + NVML (GPU), IOCTL ổ đĩa + SMART NVMe/SATA, GetAdaptersAddresses (mạng).
//! Phần nào Windows không cung cấp không cần driver (vd công suất CPU) → None + ghi lý do ở `notes`.

use std::collections::{BTreeMap, HashMap};
use std::ffi::c_void;
use std::sync::{LazyLock, Mutex};
use std::time::Instant;

use serde::Serialize;
use sysinfo::{Components, MemoryRefreshKind, Networks, RefreshKind, System};
use windows::core::PCWSTR;
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Dxgi::{CreateDXGIFactory1, IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows::Win32::NetworkManagement::IpHelper::{
    GetAdaptersAddresses, GET_ADAPTERS_ADDRESSES_FLAGS, IP_ADAPTER_ADDRESSES_LH,
};
use windows::Win32::NetworkManagement::Ndis::IfOperStatusUp;
use windows::Win32::Networking::WinSock::{AF_INET, AF_INET6, AF_UNSPEC, SOCKADDR, SOCKADDR_IN, SOCKADDR_IN6};
use windows::Win32::System::Ioctl::{
    IOCTL_DISK_GET_LENGTH_INFO, StorageDeviceProperty, StorageDeviceSeekPenaltyProperty,
};
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::{GetPerformanceInfo, PERFORMANCE_INFORMATION};
use windows::Win32::System::Registry::*;
use windows::Win32::System::SystemInformation::{GetSystemFirmwareTable, GetTickCount64, RSMB};
use windows::Win32::System::Threading::{IsProcessorFeaturePresent, PF_VIRT_FIRMWARE_ENABLED};

use crate::cpuinfo;
use crate::drive_stats::{self, SmartAttr, SmartInfo};
use crate::drives;
use crate::util::{u16_at, u32_at, wide};

/* ============================== kiểu dữ liệu ============================== */

#[derive(Serialize, Clone, Debug, Default)]
pub struct CpuHw {
    pub name: String,
    pub physical_cores: usize,
    pub logical_cores: usize,
    pub p_cores: usize,
    pub e_cores: usize,
    pub base_mhz: u32,
    /// xung hiện tại ước lượng (base × % Processor Performance)
    pub current_mhz: u32,
    pub temp_c: Option<f32>,
    pub temp_source: String,
    pub power_w: Option<f32>,
    pub l1_kb: u64,
    pub l2_kb: u64,
    pub l3_kb: u64,
    pub virtualization: String,
    pub processes: u32,
    pub threads: u32,
    pub handles: u32,
    pub uptime_s: u64,
    pub per_thread: Vec<f32>,
}

#[derive(Serialize, Clone, Debug, Default, PartialEq)]
pub struct Dimm {
    pub locator: String,
    pub bank: String,
    pub manufacturer: String,
    pub part: String,
    pub serial: String,
    pub capacity_mb: u64,
    pub speed_mhz: u16,
    pub configured_mhz: u16,
    pub form_factor: String,
    pub memory_type: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct RamHw {
    pub total: u64,
    pub used: u64,
    pub available: u64,
    pub committed: u64,
    pub commit_limit: u64,
    pub cached: u64,
    pub paged_pool: u64,
    pub nonpaged_pool: u64,
    pub compressed: Option<u64>,
    pub slots_used: usize,
    pub slots_total: usize,
    pub speed_mhz: u16,
    pub form_factor: String,
    pub dimms: Vec<Dimm>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct DiskHw {
    pub number: u32,
    pub letters: String,
    pub model: String,
    pub vendor: String,
    pub firmware: String,
    pub serial: String,
    pub bus: String,
    /// "SSD" | "HDD" | "—"
    pub kind: String,
    pub capacity: u64,
    pub smart: Option<SmartInfo>,
    pub smart_attrs: Vec<SmartAttr>,
    /// lý do chưa đọc được SMART
    pub smart_note: String,
    pub busy_pct: Option<f32>,
    pub read_mbs: Option<f32>,
    pub write_mbs: Option<f32>,
    pub resp_ms: Option<f32>,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct GpuEngine {
    pub name: String,
    pub util: f32,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct GpuHw {
    pub name: String,
    pub vendor: String,
    pub driver_version: String,
    pub driver_date: String,
    pub vram_total: u64,
    pub vram_used: Option<u64>,
    pub shared_used: Option<u64>,
    pub shared_total: u64,
    pub util: Option<f32>,
    pub engines: Vec<GpuEngine>,
    pub temp_c: Option<f32>,
    pub power_w: Option<f32>,
    pub clock_mhz: Option<u32>,
    pub fan: Option<u32>,
    pub note: String,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct NetHw {
    pub name: String,
    pub description: String,
    pub mac: String,
    pub up: bool,
    pub speed_mbps: u64,
    pub ipv4: Vec<String>,
    pub ipv6: Vec<String>,
    pub rx_mbps: f32,
    pub tx_mbps: f32,
}

#[derive(Serialize, Clone, Debug, Default)]
pub struct Hardware {
    pub cpu: CpuHw,
    pub ram: RamHw,
    pub disks: Vec<DiskHw>,
    pub gpus: Vec<GpuHw>,
    pub nets: Vec<NetHw>,
    pub notes: Vec<String>,
}

/* ============================== PDH ============================== */

const SCALARS: &[&str] = &[
    r"\Processor Information(_Total)\Processor Frequency",
    r"\Processor Information(_Total)\% Processor Performance",
    r"\Memory\Pool Paged Bytes",
    r"\Memory\Pool Nonpaged Bytes",
    r"\Memory\Compressed Bytes",
];

const ARRAYS: &[&str] = &[
    r"\Thermal Zone Information(*)\Temperature",
    r"\GPU Engine(*)\Utilization Percentage",
    r"\GPU Adapter Memory(*)\Dedicated Usage",
    r"\GPU Adapter Memory(*)\Shared Usage",
    r"\PhysicalDisk(*)\% Disk Time",
    r"\PhysicalDisk(*)\Avg. Disk sec/Transfer",
    r"\PhysicalDisk(*)\Disk Read Bytes/sec",
    r"\PhysicalDisk(*)\Disk Write Bytes/sec",
];

struct HwPdh {
    q: PDH_HQUERY,
    c: Vec<(String, Option<PDH_HCOUNTER>)>,
}

impl HwPdh {
    fn new() -> Self {
        let mut q = PDH_HQUERY::default();
        let mut c = Vec::new();
        unsafe {
            if PdhOpenQueryW(PCWSTR::null(), 0, &mut q) != 0 {
                return Self { q: PDH_HQUERY::default(), c };
            }
            for &p in SCALARS.iter().chain(ARRAYS.iter()) {
                let mut h = PDH_HCOUNTER::default();
                let w = wide(p);
                let ok = PdhAddEnglishCounterW(q, PCWSTR(w.as_ptr()), 0, &mut h) == 0;
                c.push((p.to_string(), ok.then_some(h)));
            }
            PdhCollectQueryData(q);
        }
        Self { q, c }
    }
    fn collect(&self) {
        if !self.q.is_invalid() {
            unsafe {
                PdhCollectQueryData(self.q);
            }
        }
    }
    fn counter(&self, path: &str) -> Option<PDH_HCOUNTER> {
        self.c.iter().find(|(p, _)| p == path)?.1
    }
    fn scalar(&self, path: &str) -> Option<f64> {
        let h = self.counter(path)?;
        let mut v = PDH_FMT_COUNTERVALUE::default();
        let r = unsafe { PdhGetFormattedCounterValue(h, PDH_FMT_DOUBLE, None, &mut v) };
        (r == 0 && v.CStatus == 0).then(|| unsafe { v.Anonymous.doubleValue })
    }
    fn array(&self, path: &str) -> Vec<(String, f64)> {
        let Some(h) = self.counter(path) else { return vec![] };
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

impl Drop for HwPdh {
    fn drop(&mut self) {
        if !self.q.is_invalid() {
            unsafe {
                let _ = PdhCloseQuery(self.q);
            }
        }
    }
}

unsafe impl Send for HwPdh {}

static PDH: LazyLock<Mutex<Option<HwPdh>>> = LazyLock::new(|| Mutex::new(None));

/* ============================== SMBIOS (RAM) ============================== */

#[derive(Default, Debug, PartialEq)]
pub struct Smbios {
    pub slots_total: usize,
    pub arrays: usize,
    pub dimms: Vec<Dimm>,
}

fn smbios_ff(v: u8) -> String {
    match v {
        0x01 => "Khác".into(),
        0x02 => "Không rõ".into(),
        0x09 => "DIMM".into(),
        0x0B => "Row of chips".into(),
        0x0D => "SODIMM".into(),
        0x0F => "FB-DIMM".into(),
        0x10 => "Die".into(),
        _ => format!("loại 0x{v:02X}"),
    }
}

fn smbios_mem(v: u8) -> String {
    match v {
        0x12 => "DDR".into(),
        0x13 => "DDR2".into(),
        0x18 => "DDR3".into(),
        0x1A => "DDR4".into(),
        0x1E => "LPDDR4".into(),
        0x22 => "DDR5".into(),
        0x23 => "LPDDR5".into(),
        _ => format!("mã 0x{v:02X}"),
    }
}

fn smbios_get<'a>(strs: &'a [String], idx: u8) -> String {
    if idx == 0 {
        return String::new();
    }
    strs.get(idx as usize - 1).cloned().unwrap_or_default()
}

/// Phân tích bảng cấu trúc SMBIOS (bỏ 8 byte RawSMBIOSData ở đầu). Hàm thuần để test.
pub fn parse_smbios(data: &[u8]) -> Smbios {
    let mut out = Smbios::default();
    let mut off = 0usize;
    while off + 4 <= data.len() {
        let ty = data[off];
        let len = data[off + 1] as usize;
        if len < 4 || off + len > data.len() {
            break;
        }
        let fmt = &data[off..off + len];
        // đọc chuỗi kết thúc bằng 00 00
        let start = off + len;
        let mut strs: Vec<String> = Vec::new();
        let mut i = start;
        let mut next = data.len();
        while i < data.len() {
            if data[i] == 0 {
                if i + 1 < data.len() && data[i + 1] == 0 {
                    next = i + 2;
                    break;
                }
                i += 1;
                continue;
            }
            let s = i;
            while i < data.len() && data[i] != 0 {
                i += 1;
            }
            strs.push(String::from_utf8_lossy(&data[s..i]).trim().to_string());
            if i + 1 < data.len() && data[i + 1] == 0 {
                next = i + 2;
                break;
            }
            i += 1;
        }
        if next == data.len() && i >= data.len() {
            next = data.len();
        }
        match ty {
            16 => {
                out.arrays += 1;
                if len >= 0x0F {
                    out.slots_total += u16_at(fmt, 0x0D) as usize;
                }
            }
            17 => {
                let mut cap_mb = 0u64;
                if len >= 0x0E {
                    let sz = u16_at(fmt, 0x0C);
                    if sz == 0x7FFF && len >= 0x20 {
                        cap_mb = u32_at(fmt, 0x1C) as u64;
                    } else if sz & 0x8000 != 0 {
                        cap_mb = ((sz & 0x7FFF) as u64) / 1024;
                    } else {
                        cap_mb = sz as u64;
                    }
                }
                if cap_mb > 0 {
                    let d = Dimm {
                        locator: if len > 0x10 { smbios_get(&strs, fmt[0x10]) } else { String::new() },
                        bank: if len > 0x11 { smbios_get(&strs, fmt[0x11]) } else { String::new() },
                        manufacturer: if len > 0x17 { smbios_get(&strs, fmt[0x17]) } else { String::new() },
                        serial: if len > 0x18 { smbios_get(&strs, fmt[0x18]) } else { String::new() },
                        part: if len > 0x1A { smbios_get(&strs, fmt[0x1A]) } else { String::new() },
                        capacity_mb: cap_mb,
                        speed_mhz: if len > 0x16 { u16_at(fmt, 0x15) } else { 0 },
                        configured_mhz: if len >= 0x22 { u16_at(fmt, 0x20) } else { 0 },
                        form_factor: if len > 0x0E { smbios_ff(fmt[0x0E]) } else { String::new() },
                        memory_type: if len > 0x12 { smbios_mem(fmt[0x12]) } else { String::new() },
                    };
                    out.dimms.push(d);
                }
            }
            _ => {}
        }
        off = next;
        if off <= start {
            break;
        }
    }
    out
}

fn smbios_now() -> Smbios {
    unsafe {
        let n = GetSystemFirmwareTable(RSMB, 0, None);
        if n <= 8 {
            return Smbios::default();
        }
        let mut buf = vec![0u8; n as usize];
        let got = GetSystemFirmwareTable(RSMB, 0, Some(&mut buf));
        if got <= 8 {
            return Smbios::default();
        }
        buf.truncate(got as usize);
        parse_smbios(&buf[8..])
    }
}

/* ============================== CPU ============================== */

fn thermal_to_c(v: f64) -> Option<f32> {
    if !v.is_finite() || v <= 0. {
        return None;
    }
    let c = if v > 2000. {
        v / 10. - 273.15
    } else if v > 150. {
        v - 273.15
    } else {
        v
    };
    (c > -20. && c < 130.).then_some(c as f32)
}

static COMPS: LazyLock<Mutex<Components>> = LazyLock::new(|| Mutex::new(Components::new_with_refreshed_list()));

fn cpu_temp_sysinfo() -> Option<f32> {
    let mut c = COMPS.lock().unwrap();
    c.refresh(false);
    let mut best: Option<f32> = None;
    for x in c.iter() {
        let l = x.label().to_ascii_lowercase();
        if l.contains("gpu") || l.contains("nvme") || l.contains("ssd") || l.contains("composite") || l.contains("acpitz") {
            continue;
        }
        if ["cpu", "core", "package", "k10temp", "tctl", "coretemp", "tz", "computer"].iter().any(|k| l.contains(k)) {
            if let Some(t) = x.temperature() {
                if t.is_finite() && t > 0. && t < 130. {
                    best = Some(best.map_or(t, |b| b.max(t)));
                }
            }
        }
    }
    best
}

fn hypervisor_present() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        let id = std::arch::x86_64::__cpuid(1);
        (id.ecx & (1 << 31)) != 0
    }
    #[cfg(not(any(target_arch = "x86_64", target_arch = "x86")))]
    {
        false
    }
}

fn cpu_info(pdh: &HwPdh) -> CpuHw {
    let sys = System::new_with_specifics(RefreshKind::nothing().with_cpu(sysinfo::CpuRefreshKind::nothing().with_frequency()));
    let cpus = sys.cpus();
    let name = cpus.first().map(|c| c.brand().trim().to_string()).unwrap_or_default();
    let logical = cpus.len();
    let base = cpus.first().map(|c| c.frequency()).unwrap_or(0) as u32;
    let cores = cpuinfo::cores();
    let phys = if cores.is_empty() { (logical / 2).max(1) } else { cores.len() };
    let max_eff = cores.iter().map(|c| c.eff).max().unwrap_or(0);
    let min_eff = cores.iter().map(|c| c.eff).min().unwrap_or(0);
    let hybrid = max_eff != min_eff;
    let p_cores = if hybrid { cores.iter().filter(|c| c.eff == max_eff).count() } else { phys };
    let e_cores = if hybrid { cores.len().saturating_sub(p_cores) } else { 0 };
    let caches = cpuinfo::caches();
    let pi = perf_info();
    let freq = pdh.scalar(r"\Processor Information(_Total)\Processor Frequency").filter(|v| *v > 100.);
    let perf = pdh.scalar(r"\Processor Information(_Total)\% Processor Performance").filter(|v| *v > 1.);
    let eff_base = freq.map(|f| f as u32).unwrap_or(base);
    let current = match (eff_base, perf) {
        (b, Some(p)) if b > 0 => (b as f64 * p / 100.).round() as u32,
        (b, None) => b,
        _ => 0,
    };
    let mut temp = cpu_temp_sysinfo();
    let mut source = if temp.is_some() { "cảm biến sysinfo" } else { "" };
    if temp.is_none() {
        let vals: Vec<f32> = pdh
            .array(r"\Thermal Zone Information(*)\Temperature")
            .into_iter()
            .filter_map(|(_, v)| thermal_to_c(v))
            .collect();
        if !vals.is_empty() {
            temp = Some(vals.iter().cloned().fold(0f32, f32::max));
            source = "Thermal Zone (PDH)";
        }
    }
    let virt = unsafe {
        let fw = IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED).as_bool();
        let hyp = hypervisor_present();
        format!("{}{}", if fw { "CPU hỗ trợ ảo hoá (bật trong firmware)" } else { "Firmware tắt ảo hoá" }, if hyp { " · có hypervisor" } else { "" })
    };
    let uptime_s = unsafe { GetTickCount64() } / 1000;
    CpuHw {
        name,
        physical_cores: phys,
        logical_cores: logical,
        p_cores,
        e_cores,
        base_mhz: base,
        current_mhz: current,
        temp_c: temp,
        temp_source: source.into(),
        power_w: None,
        l1_kb: caches.l1_kb,
        l2_kb: caches.l2_kb,
        l3_kb: caches.l3_kb,
        virtualization: virt,
        processes: pi.ProcessCount,
        threads: pi.ThreadCount,
        handles: pi.HandleCount,
        uptime_s,
        per_thread: crate::metrics::threads(),
    }
}

fn perf_info() -> PERFORMANCE_INFORMATION {
    let mut pi = PERFORMANCE_INFORMATION { cb: std::mem::size_of::<PERFORMANCE_INFORMATION>() as u32, ..Default::default() };
    let _ = unsafe { GetPerformanceInfo(&mut pi, pi.cb) };
    pi
}

/* ============================== RAM ============================== */

fn ram_info(pdh: &HwPdh) -> RamHw {
    let mut s = System::new_with_specifics(RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()));
    s.refresh_memory();
    let pi = perf_info();
    let page = pi.PageSize as u64;
    let smb = smbios_now();
    let speed = smb
        .dimms
        .iter()
        .map(|d| if d.configured_mhz > 0 { d.configured_mhz } else { d.speed_mhz })
        .max()
        .unwrap_or(0);
    let form = smb.dimms.first().map(|d| d.form_factor.clone()).unwrap_or_default();
    let compressed = pdh.scalar(r"\Memory\Compressed Bytes").filter(|v| *v > 0.).map(|v| v as u64);
    RamHw {
        total: s.total_memory(),
        used: s.used_memory(),
        available: s.available_memory(),
        committed: pi.CommitTotal as u64 * page,
        commit_limit: pi.CommitLimit as u64 * page,
        cached: pi.SystemCache as u64 * page,
        paged_pool: pi.KernelPaged as u64 * page,
        nonpaged_pool: pi.KernelNonpaged as u64 * page,
        compressed,
        slots_used: smb.dimms.len(),
        slots_total: smb.slots_total.max(smb.dimms.len()),
        speed_mhz: speed,
        form_factor: form,
        dimms: smb.dimms,
    }
}

/* ============================== GPU ============================== */

fn parse_luid(s: &str) -> Option<(u32, u32)> {
    let i = s.find("luid_0x")? + 7;
    let rest = &s[i..];
    let (a, rest) = rest.split_once('_')?;
    let a = u32::from_str_radix(a, 16).ok()?;
    let rest = rest.strip_prefix("0x")?;
    let b = rest.split(|c: char| !c.is_ascii_hexdigit()).next()?;
    let b = u32::from_str_radix(b, 16).ok()?;
    Some((a, b))
}

fn luid_match(inst: &str, high: u32, low: u32) -> bool {
    match parse_luid(inst) {
        Some((a, b)) => (a == high && b == low) || (a == low && b == high),
        None => false,
    }
}

fn eng_name(raw: &str) -> String {
    let r = raw.split('_').next().unwrap_or(raw);
    match r {
        "3D" => "3D".into(),
        "Copy" => "Copy".into(),
        "VideoEncode" => "Video Encode".into(),
        "VideoDecode" => "Video Decode".into(),
        "VideoProcessing" => "Video Processing".into(),
        "Compute" => "Compute".into(),
        "Security" => "Security".into(),
        "HighPriority3D" => "3D ưu tiên cao".into(),
        x => x.to_string(),
    }
}

fn parse_engtype(inst: &str) -> String {
    inst.split("engtype_").nth(1).map(eng_name).unwrap_or_else(|| "Khác".into())
}

fn gpu_drivers() -> Vec<(String, String, String)> {
    let mut out = Vec::new();
    const CLASS: &str = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    for i in 0..24 {
        let sub = format!(r"{CLASS}\{i:04}");
        let desc = reg_sz(&sub, "DriverDesc");
        let Some(desc) = desc.filter(|d| !d.trim().is_empty()) else { continue };
        let ver = reg_sz(&sub, "DriverVersion").unwrap_or_default();
        let date = reg_sz(&sub, "DriverDate").unwrap_or_default();
        out.push((desc, ver, date));
    }
    out
}

fn reg_sz(sub: &str, name: &str) -> Option<String> {
    let (ws, wn) = (wide(sub), wide(name));
    let mut n = 0u32;
    unsafe {
        let r = RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(ws.as_ptr()), PCWSTR(wn.as_ptr()), RRF_RT_REG_SZ, None, None, Some(&mut n));
        if r != ERROR_SUCCESS || n == 0 {
            return None;
        }
        let mut buf = vec![0u8; n as usize];
        let r = RegGetValueW(HKEY_LOCAL_MACHINE, PCWSTR(ws.as_ptr()), PCWSTR(wn.as_ptr()), RRF_RT_REG_SZ, None, Some(buf.as_mut_ptr() as *mut c_void), Some(&mut n));
        if r != ERROR_SUCCESS {
            return None;
        }
        let u: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        Some(crate::util::from_wide(&u))
    }
}

fn nvml_info() -> Vec<(String, Option<u32>, Option<u32>, Option<u64>, Option<f64>, Option<u32>, Option<u32>)> {
    // (tên, temp, clock, vram_used, power_w, fan, util)
    let mut out = Vec::new();
    let Ok(n) = nvml_wrapper::Nvml::init() else { return out };
    let cnt = n.device_count().unwrap_or(0);
    for i in 0..cnt {
        let Ok(d) = n.device_by_index(i) else { continue };
        let name = d.name().unwrap_or_default();
        use nvml_wrapper::enum_wrappers::device::{Clock, TemperatureSensor};
        out.push((
            name,
            d.temperature(TemperatureSensor::Gpu).ok(),
            d.clock_info(Clock::Graphics).ok(),
            d.memory_info().ok().map(|m| m.used),
            d.power_usage().ok().map(|p| p as f64 / 1000.0),
            d.fan_speed(0).ok(),
            d.utilization_rates().ok().map(|u| u.gpu),
        ));
    }
    out
}

fn gpus_info(pdh: &HwPdh) -> Vec<GpuHw> {
    let mut out: Vec<GpuHw> = Vec::new();
    let mut adapters: Vec<(String, u32, u32, u64, u64, u32)> = Vec::new(); // name, high, low, vram, shared, vendor
    unsafe {
        if let Ok(f) = CreateDXGIFactory1::<IDXGIFactory1>() {
            let mut i = 0u32;
            while let Ok(a) = f.EnumAdapters1(i) {
                i += 1;
                let Ok(d) = a.GetDesc1() else { continue };
                if (d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32) != 0 {
                    continue;
                }
                let name = crate::util::from_wide(&d.Description);
                adapters.push((name, d.AdapterLuid.HighPart as u32, d.AdapterLuid.LowPart, d.DedicatedVideoMemory as u64, d.SharedSystemMemory as u64, d.VendorId));
            }
        }
    }
    let drivers = gpu_drivers();
    let nv = if adapters.iter().any(|a| a.5 == 0x10DE) { nvml_info() } else { vec![] };
    let eng = pdh.array(r"\GPU Engine(*)\Utilization Percentage");
    let ded = pdh.array(r"\GPU Adapter Memory(*)\Dedicated Usage");
    let shr = pdh.array(r"\GPU Adapter Memory(*)\Shared Usage");
    for (idx, (name, high, low, vram, shared, vendor)) in adapters.into_iter().enumerate() {
        let mut eng_map: HashMap<String, f64> = HashMap::new();
        for (inst, v) in &eng {
            if luid_match(inst, high, low) {
                *eng_map.entry(parse_engtype(inst)).or_insert(0.) += *v;
            }
        }
        let mut engines: Vec<GpuEngine> = eng_map.into_iter().map(|(n, v)| GpuEngine { name: n, util: v.clamp(0., 100.) as f32 }).collect();
        engines.sort_by(|a, b| b.util.total_cmp(&a.util));
        let util = engines.first().map(|e| e.util);
        let vram_used = ded.iter().filter(|(i, _)| luid_match(i, high, low)).map(|(_, v)| *v as u64).reduce(|a, b| a + b);
        let shared_used = shr.iter().filter(|(i, _)| luid_match(i, high, low)).map(|(_, v)| *v as u64).reduce(|a, b| a + b);
        let drv = drivers
            .iter()
            .find(|(d, _, _)| name.to_ascii_lowercase().contains(&d.trim().to_ascii_lowercase()) || d.trim().to_ascii_lowercase().contains(&name.to_ascii_lowercase()))
            .or_else(|| drivers.get(idx));
        let (dv, dd) = drv.map(|(_, v, d)| (v.clone(), d.clone())).unwrap_or_default();
        let n = if name.to_ascii_lowercase().contains("nvidia") { nv.get(idx) } else { None };
        let vendor_name = match vendor {
            0x10DE => "NVIDIA",
            0x1002 | 0x1022 => "AMD",
            0x8086 => "Intel",
            0x1414 => "Microsoft",
            _ => "Khác",
        };
        let mut note = String::new();
        if n.is_none() && vendor != 0x10DE {
            note = "Nhiệt/công suất chỉ đọc được với GPU NVIDIA (NVML) — card này không có API chuẩn không cần driver".into();
        }
        out.push(GpuHw {
            name,
            vendor: vendor_name.into(),
            driver_version: dv,
            driver_date: dd,
            vram_total: vram,
            vram_used: vram_used.or_else(|| n.and_then(|x| x.3)),
            shared_used,
            shared_total: shared,
            util: util.or_else(|| n.and_then(|x| x.6).map(|u| u as f32)),
            engines,
            temp_c: n.and_then(|x| x.1).map(|t| t as f32),
            power_w: n.and_then(|x| x.4).map(|w| w as f32),
            clock_mhz: n.and_then(|x| x.2),
            fan: n.and_then(|x| x.5),
            note,
        });
    }
    out
}

/* ============================== ổ đĩa ============================== */

fn bus_text(b: u32) -> &'static str {
    match b {
        1 => "SCSI",
        3 => "ATA",
        7 => "USB",
        8 => "RAID",
        10 => "SAS",
        11 => "SATA",
        12 => "SD",
        13 => "MMC",
        15 => "Ảo",
        17 => "NVMe",
        _ => "khác",
    }
}

fn parse_disk_num(inst: &str) -> Option<u32> {
    let s: String = inst.chars().take_while(|c| c.is_ascii_digit()).collect();
    if s.is_empty() {
        None
    } else {
        s.parse().ok()
    }
}

fn disk_perf(pdh: &HwPdh) -> HashMap<u32, (Option<f32>, Option<f32>, Option<f32>, Option<f32>)> {
    // disk -> (busy %, read MB/s, write MB/s, response ms)
    let mut m: HashMap<u32, (Option<f32>, Option<f32>, Option<f32>, Option<f32>)> = HashMap::new();
    for (i, v) in pdh.array(r"\PhysicalDisk(*)\% Disk Time") {
        if let Some(n) = parse_disk_num(&i) {
            let e = m.entry(n).or_default();
            let cur = e.0.unwrap_or(0.);
            e.0 = Some(cur.max(v.clamp(0., 100.) as f32));
        }
    }
    for (i, v) in pdh.array(r"\PhysicalDisk(*)\Disk Read Bytes/sec") {
        if let Some(n) = parse_disk_num(&i) {
            m.entry(n).or_default().1 = Some((v / 1e6).max(0.) as f32);
        }
    }
    for (i, v) in pdh.array(r"\PhysicalDisk(*)\Disk Write Bytes/sec") {
        if let Some(n) = parse_disk_num(&i) {
            m.entry(n).or_default().2 = Some((v / 1e6).max(0.) as f32);
        }
    }
    for (i, v) in pdh.array(r"\PhysicalDisk(*)\Avg. Disk sec/Transfer") {
        if let Some(n) = parse_disk_num(&i) {
            m.entry(n).or_default().3 = Some((v * 1000.).max(0.) as f32);
        }
    }
    m
}

static SATA_CACHE: LazyLock<Mutex<HashMap<u32, (Instant, Result<SmartInfo, String>)>>> = LazyLock::new(|| Mutex::new(HashMap::new()));

fn cached_sata(num: u32) -> Result<SmartInfo, String> {
    let mut g = SATA_CACHE.lock().unwrap();
    if let Some((t, r)) = g.get(&num) {
        if t.elapsed().as_secs() < 45 {
            return r.clone();
        }
    }
    let r = drive_stats::read_sata_smart(num);
    g.insert(num, (Instant::now(), r.clone()));
    r
}

fn disks_info(pdh: &HwPdh) -> Vec<DiskHw> {
    let list = drives::list();
    let mut by_num: BTreeMap<u32, Vec<char>> = BTreeMap::new();
    let mut cap_by_num: HashMap<u32, u64> = HashMap::new();
    for d in &list {
        if d.total == 0 {
            continue;
        }
        if let Ok(n) = crate::devices::disk_number(d.letter) {
            by_num.entry(n).or_default().push(d.letter);
            cap_by_num.entry(n).and_modify(|c| *c = (*c).max(d.total)).or_insert(d.total);
        }
    }
    let perf = disk_perf(pdh);
    let mut out = Vec::new();
    for (num, letters) in by_num {
        let path = format!(r"\\.\PhysicalDrive{num}");
        let mut model = String::new();
        let mut vendor = String::new();
        let mut firmware = String::new();
        let mut serial = String::new();
        let mut bus = 0u32;
        let mut capacity = cap_by_num.get(&num).copied().unwrap_or(0);
        let mut seek: Option<bool> = None;
        if let Ok(h) = crate::util::open_path(&path, 0) {
            let mut buf = vec![0u8; 1024];
            if crate::util::ioctl(&h, windows::Win32::System::Ioctl::IOCTL_STORAGE_QUERY_PROPERTY, &crate::util::prop_query(StorageDeviceProperty.0), &mut buf).is_ok() {
                vendor = crate::util::cstr_at(&buf, u32_at(&buf, 12) as usize);
                model = crate::util::cstr_at(&buf, u32_at(&buf, 16) as usize);
                firmware = crate::util::cstr_at(&buf, u32_at(&buf, 20) as usize);
                serial = crate::util::cstr_at(&buf, u32_at(&buf, 24) as usize);
                bus = u32_at(&buf, 28);
            }
            let mut sb = [0u8; 16];
            if crate::util::ioctl(&h, windows::Win32::System::Ioctl::IOCTL_STORAGE_QUERY_PROPERTY, &crate::util::prop_query(StorageDeviceSeekPenaltyProperty.0), &mut sb).is_ok() {
                seek = Some(sb[8] != 0);
            }
            let mut lb = [0u8; 8];
            if crate::util::ioctl(&h, IOCTL_DISK_GET_LENGTH_INFO, &[], &mut lb).is_ok() {
                let len = i64::from_le_bytes(lb).max(0) as u64;
                if len > 0 {
                    capacity = capacity.max(len);
                }
            }
        }
        let kind = if bus == 17 {
            "SSD".to_string()
        } else {
            match seek {
                Some(true) => "HDD".to_string(),
                Some(false) => "SSD".to_string(),
                None => "—".to_string(),
            }
        };
        let letter = letters[0];
        let drive = list.iter().find(|d| d.letter == letter);
        let key = drive.map(drive_stats::drive_key).unwrap_or_default();
        let mut smart = if key.is_empty() { None } else { drive_stats::smart(&key) };
        let mut smart_note = String::new();
        let mut attrs: Vec<SmartAttr> = Vec::new();
        if bus == 11 || kind == "HDD" {
            match cached_sata(num) {
                Ok(s) => {
                    attrs = s.attrs.clone();
                    if smart.is_none() {
                        smart = Some(s);
                    } else if let Some(ex) = smart.as_mut() {
                        if ex.temp_c.is_none() {
                            ex.temp_c = s.temp_c;
                        }
                        if ex.wear_pct.is_none() {
                            ex.wear_pct = s.wear_pct;
                        }
                        if ex.power_on_hours.is_none() {
                            ex.power_on_hours = s.power_on_hours;
                        }
                    }
                }
                Err(e) => smart_note = e,
            }
        }
        if smart.is_none() && smart_note.is_empty() {
            if let Some(s) = drive_stats::read_smart(letter) {
                smart = Some(s);
            } else {
                smart_note = "Windows không đọc được SMART (ổ qua cầu USB hoặc thiếu quyền admin)".into();
            }
        }
        if let Some(s) = &smart {
            if attrs.is_empty() {
                attrs = s.attrs.clone();
            }
            if let Some(e) = &s.error {
                if smart_note.is_empty() {
                    smart_note = e.clone();
                }
            }
        }
        let p = perf.get(&num).copied().unwrap_or_default();
        out.push(DiskHw {
            number: num,
            letters: letters.iter().map(|c| format!("{c}:")).collect::<Vec<_>>().join(" "),
            model: if model.is_empty() { format!("Ổ đĩa {num}") } else { model },
            vendor,
            firmware,
            serial,
            bus: bus_text(bus).into(),
            kind,
            capacity,
            smart,
            smart_attrs: attrs,
            smart_note,
            busy_pct: p.0,
            read_mbs: p.1,
            write_mbs: p.2,
            resp_ms: p.3,
        });
    }
    out
}

/* ============================== mạng ============================== */

static NETS: LazyLock<Mutex<(Networks, Instant)>> = LazyLock::new(|| Mutex::new((Networks::new_with_refreshed_list(), Instant::now())));

fn ip_str(sa: *mut SOCKADDR) -> Option<String> {
    if sa.is_null() {
        return None;
    }
    unsafe {
        let fam = (*sa).sa_family;
        if fam == AF_INET {
            let sin = &*(sa as *const SOCKADDR_IN);
            let b = sin.sin_addr.S_un.S_addr.to_ne_bytes();
            Some(std::net::Ipv4Addr::from(b).to_string())
        } else if fam == AF_INET6 {
            let sin6 = &*(sa as *const SOCKADDR_IN6);
            let b = sin6.sin6_addr.u.Byte;
            Some(std::net::Ipv6Addr::from(b).to_string())
        } else {
            None
        }
    }
}

fn nets_info() -> Vec<NetHw> {
    let mut out = Vec::new();
    unsafe {
        let mut size = 0u32;
        let flags = GET_ADAPTERS_ADDRESSES_FLAGS(0);
        let _ = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, None, &mut size);
        if size == 0 {
            return out;
        }
        let mut buf = vec![0u64; (size as usize + 7) / 8];
        let r = GetAdaptersAddresses(AF_UNSPEC.0 as u32, flags, None, Some(buf.as_mut_ptr() as *mut IP_ADAPTER_ADDRESSES_LH), &mut size);
        if r != 0 {
            return out;
        }
        let rates: HashMap<String, (f64, f64)> = {
            let mut g = NETS.lock().unwrap();
            g.0.refresh(true);
            let dt = g.1.elapsed().as_secs_f64().max(0.05);
            g.1 = Instant::now();
            g.0.iter()
                .map(|(n, nw)| (n.clone(), (nw.received() as f64 * 8. / 1e6 / dt, nw.transmitted() as f64 * 8. / 1e6 / dt)))
                .collect()
        };
        let mut p = buf.as_ptr() as *const IP_ADAPTER_ADDRESSES_LH;
        while !p.is_null() {
            let a = &*p;
            p = a.Next;
            let name = a.FriendlyName.to_string().unwrap_or_default();
            if name.is_empty() {
                continue;
            }
            let desc = a.Description.to_string().unwrap_or_default();
            let mac = if a.PhysicalAddressLength > 0 {
                a.PhysicalAddress[..a.PhysicalAddressLength as usize].iter().map(|b| format!("{b:02X}")).collect::<Vec<_>>().join(":")
            } else {
                String::new()
            };
            let mut v4 = Vec::new();
            let mut v6 = Vec::new();
            let mut u = a.FirstUnicastAddress;
            while !u.is_null() {
                let ua = &*u;
                if let Some(ip) = ip_str(ua.Address.lpSockaddr) {
                    if ua.Address.lpSockaddr.as_ref().is_some_and(|sa| sa.sa_family == AF_INET) {
                        v4.push(ip);
                    } else {
                        v6.push(ip);
                    }
                }
                u = ua.Next;
            }
            let speed = a.ReceiveLinkSpeed.max(a.TransmitLinkSpeed) / 1_000_000;
            let (rx, tx) = rates
                .iter()
                .find(|(n, _)| n.as_str() == name || desc.contains(n.as_str()) || name.contains(n.as_str()))
                .map(|(_, v)| *v)
                .unwrap_or((0., 0.));
            if a.OperStatus == IfOperStatusUp || !v4.is_empty() || !v6.is_empty() {
                out.push(NetHw {
                    name,
                    description: desc,
                    mac,
                    up: a.OperStatus == IfOperStatusUp,
                    speed_mbps: speed,
                    ipv4: v4,
                    ipv6: v6,
                    rx_mbps: rx as f32,
                    tx_mbps: tx as f32,
                });
            }
        }
    }
    out.sort_by(|a, b| b.up.cmp(&a.up).then(a.name.cmp(&b.name)));
    out
}

/* ============================== gói tổng hợp ============================== */

/// Chụp toàn bộ thông số phần cứng (gọi ở luồng nền khi trang đang mở).
pub fn snapshot() -> Hardware {
    let mut notes: Vec<String> = Vec::new();
    let (cpu, ram, gpus, disks, nets) = {
        let mut g = PDH.lock().unwrap();
        let pdh = g.get_or_insert_with(HwPdh::new);
        pdh.collect();
        let cpu = cpu_info(pdh);
        let ram = ram_info(pdh);
        let gpus = gpus_info(pdh);
        let disks = disks_info(pdh);
        let nets = nets_info();
        (cpu, ram, gpus, disks, nets)
    };
    if cpu.power_w.is_none() {
        notes.push("Công suất CPU: Windows không có bộ đếm/API chuẩn không cần driver nhân — bỏ qua (GPU NVIDIA đọc qua NVML).".into());
    }
    if cpu.temp_c.is_none() {
        notes.push("Nhiệt CPU: không có cảm biến sysinfo lẫn Thermal Zone PDH trên máy này — bỏ qua.".into());
    }
    if ram.compressed.is_none() {
        notes.push("Nén bộ nhớ: Windows không công bố bộ đếm ổn định — hiện —.".into());
    }
    if gpus.iter().any(|g| g.temp_c.is_none()) {
        notes.push("Nhiệt/công suất GPU: chỉ đọc được với NVIDIA (NVML); card khác không có API chuẩn không cần driver.".into());
    }
    Hardware { cpu, ram, disks, gpus, nets, notes }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn st(ty: u8, fields: &[u8], strings: &[&str]) -> Vec<u8> {
        let len = 4 + fields.len();
        let mut v = vec![ty, len as u8, 0, 0];
        v.extend_from_slice(fields);
        if strings.is_empty() {
            v.push(0);
        }
        for s in strings {
            v.extend_from_slice(s.as_bytes());
            v.push(0);
        }
        v.push(0);
        v
    }

    #[test]
    fn smbios_doc_thanh_ram() {
        // type 16: slots = 2 (offset 0x0D)
        let mut f16 = vec![0u8; 0x0F - 4];
        f16[0x0D - 4..0x0F - 4].copy_from_slice(&2u16.to_le_bytes());
        let mut data = st(16, &f16, &[]);
        // type 17: size 16384 MB (offset 0x0C), speed 3200, configured 2933, form 0x0D SODIMM, type 0x22 DDR5
        let mut f17 = vec![0u8; 0x22 - 4];
        f17[0x0C - 4..0x0E - 4].copy_from_slice(&16384u16.to_le_bytes());
        f17[0x0E - 4] = 0x0D;
        f17[0x10 - 4] = 1; // locator string 1
        f17[0x12 - 4] = 0x22;
        f17[0x15 - 4..0x17 - 4].copy_from_slice(&3200u16.to_le_bytes());
        f17[0x17 - 4] = 2; // manufacturer
        f17[0x1A - 4] = 3; // part
        f17[0x20 - 4..0x22 - 4].copy_from_slice(&2933u16.to_le_bytes());
        data.extend(st(17, &f17, &["SODIMM0", "Samsung", "M425R2GA3BB0"]));
        let s = parse_smbios(&data);
        assert_eq!(s.slots_total, 2);
        assert_eq!(s.dimms.len(), 1);
        let d = &s.dimms[0];
        assert_eq!(d.locator, "SODIMM0");
        assert_eq!(d.manufacturer, "Samsung");
        assert_eq!(d.part, "M425R2GA3BB0");
        assert_eq!(d.capacity_mb, 16384);
        assert_eq!(d.speed_mhz, 3200);
        assert_eq!(d.configured_mhz, 2933);
        assert_eq!(d.form_factor, "SODIMM");
        assert_eq!(d.memory_type, "DDR5");
        assert!(parse_smbios(&[]).dimms.is_empty());
    }

    #[test]
    fn nhiet_do_va_ten_engine() {
        assert!((thermal_to_c(315.).unwrap() - 41.85).abs() < 0.02);
        assert!((thermal_to_c(3150.).unwrap() - 41.85).abs() < 0.02);
        assert_eq!(thermal_to_c(42.), Some(42.));
        assert_eq!(thermal_to_c(0.), None);
        assert_eq!(parse_luid("pid_1_luid_0x00000000_0x0000ABCD_phys_0_eng_0_engtype_3D"), Some((0, 0xABCD)));
        assert!(luid_match("pid_1_luid_0x00000000_0x0000ABCD_phys_0_eng_0_engtype_3D", 0, 0xABCD));
        assert!(luid_match("luid_0x0000ABCD_0x00000000_phys_0", 0, 0xABCD));
        assert_eq!(parse_engtype("pid_1_luid_0x0_0x0_phys_0_eng_1_engtype_VideoEncode"), "Video Encode");
        assert_eq!(parse_engtype("pid_1_luid_0x0_0x0_phys_0_eng_0_engtype_3D"), "3D");
        assert_eq!(parse_disk_num("0 C: D:"), Some(0));
        assert_eq!(parse_disk_num("12"), Some(12));
        assert_eq!(parse_disk_num("_Total"), None);
    }
}
