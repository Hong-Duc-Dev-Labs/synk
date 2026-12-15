//! Tên/màu riêng của từng ổ (theo serial), lịch sử ghi/đọc theo ngày và thông tin sức khoẻ (SMART/NVMe).
//! Dữ liệu nằm ở `%LOCALAPPDATA%\S.ynk\drives.json` (một file nhỏ, ghi nguyên tử khi thay đổi).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};
use windows::Win32::System::Ioctl::{
    IOCTL_STORAGE_QUERY_PROPERTY, StorageAdapterTemperatureProperty, StorageDeviceProtocolSpecificProperty, StorageDeviceTemperatureProperty,
};

use crate::util::*;

pub const COLORS: [&str; 8] = ["#d4f03c", "#64d5f0", "#c8a6ff", "#ffb36b", "#7ee2a0", "#ff9db0", "#9aa7c7", "#f4f4f4"];

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct Profile {
    /// tên do người dùng đặt (rỗng = dùng tên ổ/label)
    pub name: String,
    pub color: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct DayUsage {
    pub write: u64,
    pub read: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct SmartInfo {
    pub temp_c: Option<i32>,
    /// % tuổi thọ đã dùng (0 = mới, 100 = hết)
    pub wear_pct: Option<u8>,
    pub written_bytes: Option<u64>,
    pub read_bytes: Option<u64>,
    pub power_on_hours: Option<u64>,
    pub power_cycles: Option<u64>,
    /// nguồn đọc: "nvme" · "temp"
    pub source: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct DriveRecord {
    pub profile: Profile,
    /// ngày YYYY-MM-DD → byte ghi/đọc ước lượng từ bộ đếm Windows
    pub days: BTreeMap<String, DayUsage>,
    pub total_write: u64,
    pub total_read: u64,
    pub smart: Option<SmartInfo>,
    /// Unix ms lần đọc SMART gần nhất
    pub smart_at: u64,
    pub last_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Store {
    pub version: u32,
    /// serial ổ đang chọn làm đích (rỗng = ổ USB đầu tiên)
    pub selected: Option<String>,
    pub drives: BTreeMap<String, DriveRecord>,
}

static STORE: Mutex<Option<Store>> = Mutex::new(None);
static DIRTY: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn store_path() -> PathBuf {
    crate::settings::settings_file().with_file_name("drives.json")
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn load_file(path: &Path) -> Store {
    let mut s: Store = std::fs::read_to_string(path)
        .ok()
        .and_then(|x| serde_json::from_str(x.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    s.version = 1;
    s
}

fn save_file(path: &Path, s: &Store) {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = path.with_extension("json.tmp");
    if let Ok(txt) = serde_json::to_string(s) {
        if std::fs::write(&tmp, txt).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

fn with_store<R>(f: impl FnOnce(&mut Store) -> R) -> R {
    let path = store_path();
    let mut g = STORE.lock().unwrap();
    let s = g.get_or_insert_with(|| load_file(&path));
    f(s)
}

/// Khoá ổn định cho một ổ: serial (đã bỏ khoảng trắng) hoặc hãng + dòng nếu serial rỗng.
pub fn drive_key(d: &crate::drives::Drive) -> String {
    let s = d.serial.trim();
    if !s.is_empty() {
        return s.to_string();
    }
    format!("{}:{}", d.vendor.trim(), d.product.trim())
}

pub fn key_of_serial(serial: &str) -> String {
    serial.trim().to_string()
}

pub fn flush_if_dirty() {
    if DIRTY.swap(false, std::sync::atomic::Ordering::SeqCst) {
        let path = store_path();
        let g = STORE.lock().unwrap();
        if let Some(s) = g.as_ref() {
            save_file(&path, s);
        }
    }
}

pub fn flush() {
    DIRTY.store(true, std::sync::atomic::Ordering::SeqCst);
    flush_if_dirty();
}

pub fn selected_serial() -> Option<String> {
    with_store(|s| s.selected.clone()).filter(|x| !x.trim().is_empty())
}

pub fn select(serial: &str) {
    let key = key_of_serial(serial);
    with_store(|s| s.selected = (!key.is_empty()).then_some(key));
    flush();
}

pub fn profile(serial: &str) -> Profile {
    let view = with_store(|s| s.drives.get(&key_of_serial(serial)).map(|r| r.profile.clone()).unwrap_or_default());
    if view.color.trim().is_empty() {
        Profile { color: COLORS[0].to_string(), ..view }
    } else {
        view
    }
}

pub fn set_profile(serial: &str, name: &str, color: &str) {
    let key = key_of_serial(serial);
    if key.is_empty() {
        return;
    }
    let color = color.trim();
    let color = if color.is_empty() { COLORS[0] } else { color };
    with_store(|s| {
        let r = s.drives.entry(key).or_default();
        r.profile = Profile { name: name.trim().to_string(), color: color.to_string() };
    });
    flush();
}

fn today() -> String {
    crate::cleanup::today()
}

/// Cộng dồn byte ghi/đọc ước lượng trong nhịp hiện tại vào ngày hôm nay (chỉ sửa RAM, chờ `flush_if_dirty`).
pub fn record_io(serial: &str, name: &str, write: u64, read: u64) {
    let key = key_of_serial(serial);
    if key.is_empty() || (write == 0 && read == 0) {
        return;
    }
    let day = today();
    with_store(|s| {
        let r = s.drives.entry(key).or_default();
        if !name.trim().is_empty() && r.last_name.is_empty() {
            r.last_name = name.trim().to_string();
        }
        let d = r.days.entry(day).or_default();
        d.write = d.write.saturating_add(write);
        d.read = d.read.saturating_add(read);
        r.total_write = r.total_write.saturating_add(write);
        r.total_read = r.total_read.saturating_add(read);
        // giữ tối đa 180 ngày
        if r.days.len() > 180 {
            let oldest = r.days.keys().next().cloned();
            if let Some(k) = oldest {
                r.days.remove(&k);
            }
        }
    });
    DIRTY.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Tổng ghi/đọc của hôm nay và tổng mọi ngày, cùng 7 ngày gần nhất (cũ → mới).
pub fn usage(serial: &str) -> (DayUsage, DayUsage, Vec<(String, DayUsage)>) {
    let key = key_of_serial(serial);
    let day = today();
    with_store(|s| {
        let Some(r) = s.drives.get(&key) else {
            return (DayUsage::default(), DayUsage::default(), Vec::new());
        };
        let today = r.days.get(&day).cloned().unwrap_or_default();
        let total = DayUsage { write: r.total_write, read: r.total_read };
        let mut days: Vec<(String, DayUsage)> = r.days.iter().rev().take(7).map(|(k, v)| (k.clone(), v.clone())).collect();
        days.reverse();
        (today, total, days)
    })
}

pub fn record(serial: &str) -> Option<DriveRecord> {
    let key = key_of_serial(serial);
    with_store(|s| s.drives.get(&key).cloned())
}

pub fn smart(serial: &str) -> Option<SmartInfo> {
    record(serial).and_then(|r| r.smart)
}

fn set_smart(serial: &str, smart: SmartInfo) {
    let key = key_of_serial(serial);
    if key.is_empty() {
        return;
    }
    with_store(|s| {
        let r = s.drives.entry(key).or_default();
        r.smart = Some(smart);
        r.smart_at = now_ms();
    });
    DIRTY.store(true, std::sync::atomic::Ordering::SeqCst);
}

/// Xoá lịch sử của một ổ (giữ tên/màu).
pub fn clear_usage(serial: &str) {
    let key = key_of_serial(serial);
    with_store(|s| {
        if let Some(r) = s.drives.get_mut(&key) {
            r.days.clear();
            r.total_write = 0;
            r.total_read = 0;
        }
    });
    flush();
}

/* ------------------------------ SMART: NVMe / nhiệt độ Windows ------------------------------ */

fn i16_at(b: &[u8], o: usize) -> i16 {
    i16::from_le_bytes([b[o], b[o + 1]])
}

fn u128_at(b: &[u8], o: usize) -> u128 {
    let mut a = [0u8; 16];
    a.copy_from_slice(&b[o..o + 16]);
    u128::from_le_bytes(a)
}

fn temperature(h: &Handle, prop: i32) -> Option<i32> {
    let mut out = vec![0u8; 512];
    ioctl(h, IOCTL_STORAGE_QUERY_PROPERTY, &prop_query(prop), &mut out).ok()?;
    let count = u16_at(&out, 12) as usize;
    if count == 0 {
        return None;
    }
    let t = i16_at(&out, 24 + 2);
    (t > -100 && t < 200).then_some(t as i32)
}

fn nvme_health(h: &Handle) -> Option<SmartInfo> {
    const DATA_OFF: usize = 40;
    const LOG_LEN: usize = 512;
    let mut q = vec![0u8; 8 + DATA_OFF + LOG_LEN];
    q[0..4].copy_from_slice(&StorageDeviceProtocolSpecificProperty.0.to_le_bytes());
    let p = 8;
    q[p..p + 4].copy_from_slice(&3u32.to_le_bytes()); // ProtocolTypeNvme
    q[p + 4..p + 8].copy_from_slice(&2u32.to_le_bytes()); // NVMeDataTypeLogPage
    q[p + 8..p + 12].copy_from_slice(&2u32.to_le_bytes()); // log 0x02
    q[p + 16..p + 20].copy_from_slice(&(DATA_OFF as u32).to_le_bytes());
    q[p + 20..p + 24].copy_from_slice(&(LOG_LEN as u32).to_le_bytes());
    let mut out = vec![0u8; q.len()];
    ioctl(h, IOCTL_STORAGE_QUERY_PROPERTY, &q, &mut out).ok()?;
    let off = 8 + u32_at(&out, 8 + 16) as usize;
    if off + LOG_LEN > out.len() {
        return None;
    }
    Some(parse_nvme_smart(&out[off..off + LOG_LEN]))
}

/// NVMe SMART / Health Information Log (log page 0x02, 512 byte).
fn parse_nvme_smart(log: &[u8]) -> SmartInfo {
    let unit = 512_000u128;
    let temp = u16_at(log, 1) as i32 - 273;
    SmartInfo {
        temp_c: (temp > -100 && temp < 200).then_some(temp),
        wear_pct: Some(log[5]),
        written_bytes: u128_at(log, 48).checked_mul(unit).map(|v| v.min(u64::MAX as u128) as u64),
        read_bytes: u128_at(log, 32).checked_mul(unit).map(|v| v.min(u64::MAX as u128) as u64),
        power_on_hours: Some(u128_at(log, 128).min(u64::MAX as u128) as u64),
        power_cycles: Some(u128_at(log, 112).min(u64::MAX as u128) as u64),
        source: "nvme".into(),
    }
}

/// Đọc thông tin sức khoẻ của ổ `letter`. Có thể trả None nếu Windows không cho đọc (ổ qua cầu USB / thiếu quyền).
pub fn read_smart(letter: char) -> Option<SmartInfo> {
    let num = crate::devices::disk_number(letter).ok()?;
    let path = format!(r"\\.\PhysicalDrive{num}");
    let h0 = open_path(&path, 0).ok();
    let hrw = open_path(&path, GENERIC_READ.0 | GENERIC_WRITE.0).ok();
    let handles: Vec<&Handle> = [h0.as_ref(), hrw.as_ref()].into_iter().flatten().collect();
    for h in &handles {
        if let Some(mut s) = nvme_health(h) {
            if s.temp_c.is_none() {
                s.temp_c = temperature(h, StorageDeviceTemperatureProperty.0)
                    .or_else(|| temperature(h, StorageAdapterTemperatureProperty.0));
            }
            return Some(s);
        }
    }
    for h in &handles {
        if let Some(t) = temperature(h, StorageDeviceTemperatureProperty.0).or_else(|| temperature(h, StorageAdapterTemperatureProperty.0)) {
            return Some(SmartInfo { temp_c: Some(t), source: "temp".into(), ..Default::default() });
        }
    }
    None
}

/// Đọc SMART rồi lưu vào hồ sơ của ổ (không ghi đè bằng None nếu trước đó đã có dữ liệu).
pub fn refresh_smart(letter: char, serial: &str) -> Option<SmartInfo> {
    match read_smart(letter) {
        Some(s) => {
            if !serial.trim().is_empty() {
                set_smart(serial, s.clone());
            }
            Some(s)
        }
        None => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usage_and_profile_roundtrip() {
        let path = std::env::temp_dir().join(format!("synk-drives-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        let mut s = Store::default();
        {
            let r = s.drives.entry("SERIAL1".into()).or_default();
            r.profile = Profile { name: "Ổ công việc".into(), color: COLORS[1].into() };
            let d = r.days.entry("2026-12-15".into()).or_default();
            d.write += 1_000_000;
            d.read += 500;
            r.total_write += 1_000_000;
            r.total_read += 500;
        }
        save_file(&path, &s);
        let got = load_file(&path);
        assert_eq!(got.drives["SERIAL1"].profile.name, "Ổ công việc");
        assert_eq!(got.drives["SERIAL1"].days["2026-12-15"].write, 1_000_000);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn nvme_log_parse() {
        let mut log = vec![0u8; 512];
        let t = 315u16; // 42 °C
        log[1..3].copy_from_slice(&t.to_le_bytes());
        log[5] = 7;
        log[32..48].copy_from_slice(&(1_000u128).to_le_bytes());
        log[48..64].copy_from_slice(&(2_000u128).to_le_bytes());
        log[112..128].copy_from_slice(&(11u128).to_le_bytes());
        log[128..144].copy_from_slice(&(1234u128).to_le_bytes());
        let s = parse_nvme_smart(&log);
        assert_eq!(s.temp_c, Some(42));
        assert_eq!(s.wear_pct, Some(7));
        assert_eq!(s.written_bytes, Some(2_000 * 512_000));
        assert_eq!(s.read_bytes, Some(1_000 * 512_000));
        assert_eq!(s.power_on_hours, Some(1234));
        assert_eq!(s.power_cycles, Some(11));
        assert_eq!(s.source, "nvme");
    }

    #[test]
    #[ignore]
    fn doc_smart() {
        for d in crate::drives::list() {
            println!("{}: {:?}", d.letter, read_smart(d.letter));
        }
    }
}
