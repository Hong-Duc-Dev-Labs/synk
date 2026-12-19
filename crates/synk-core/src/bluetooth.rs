//! Pin các thiết bị Bluetooth đang kết nối + lịch sử theo dõi.
//!
//! Windows đã có sẵn mức pin của thiết bị BLE trong thuộc tính PnP của devnode:
//! `DEVPROPKEY {104EA319-6EE2-4701-BD47-8DDBF425BBE5}, 2` (kiểu BYTE, 0–100 %).
//! Ta đọc thẳng bằng SetupAPI (không cần PowerShell, không cần quyền admin), gộp theo địa chỉ
//! MAC Bluetooth để không bị trùng các node con (GATT service, Avrcp transport…).
//! Ngoài ra lưu snapshot pin vào `%LOCALAPPDATA%\S.ynk\bt-battery.json` để vẽ lịch sử 7 ngày.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use windows::core::{GUID, PCWSTR};
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::Properties::{DEVPROP_TYPE_BOOLEAN, DEVPROP_TYPE_BYTE, DEVPROP_TYPE_STRING, DEVPROP_TYPE_UINT32, DEVPROPTYPE};
use windows::Win32::Foundation::DEVPROPKEY;

/// `DEVPKEY_Bluetooth_BatteryLevel` — % pin 0–100 (BYTE).
pub const KEY_BATTERY_LEVEL: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    pid: 2,
};
/// `DEVPKEY_Bluetooth_DeviceAddress` — địa chỉ MAC 12 ký tự hex.
const KEY_BT_ADDRESS: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x2bd67d8b_8beb_48d5_87e0_6cda3428040a),
    pid: 1,
};
/// `DEVPKEY_Device_FriendlyName`
const KEY_FRIENDLY_NAME: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};
/// `DEVPKEY_Device_IsConnected` — true = thiết bị đang kết nối thật (không phải chỉ đã ghép/khởi động node).
const KEY_IS_CONNECTED: DEVPROPKEY = DEVPROPKEY {
    fmtid: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29),
    pid: 15,
};

/// GUID lớp thiết bị Bluetooth và lớp thiết bị âm thanh (một số tai nghe để pin ở node media).
const GUID_BLUETOOTH_CLASS: GUID = GUID::from_u128(0xe0cbf06c_cd8b_4647_bb8a_263b43f0f974);
const GUID_MEDIA_CLASS: GUID = GUID::from_u128(0x4d36e96c_e325_11ce_bfc1_08002be10318);

const SAMPLE_EVERY_MS: u64 = 10 * 60 * 1000;
const RETAIN_MS: u64 = 7 * 24 * 60 * 60 * 1000;
const MAX_SAMPLES: usize = 1008;

#[derive(Debug, Clone, Serialize, Deserialize, Default, PartialEq)]
pub struct BtDevice {
    /// địa chỉ MAC dạng hex thường (vd `ff94f151e78b`)
    pub addr: String,
    pub name: String,
    /// 0–100; None = Windows chưa có mức pin cho thiết bị này
    pub battery: Option<u8>,
    /// Windows không báo trạng thái sạc cho Bluetooth PnP — để false, UI chỉ hiện % pin
    pub charging: bool,
    pub connected: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sample {
    /// Unix ms
    pub t: u64,
    pub pct: u8,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Record {
    pub name: String,
    pub samples: Vec<Sample>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct History {
    pub version: u32,
    pub devices: BTreeMap<String, Record>,
}

static HIST: Mutex<Option<History>> = Mutex::new(None);

pub fn history_path() -> PathBuf {
    crate::settings::settings_file().with_file_name("bt-battery.json")
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn read_device_property(set: HDEVINFO, info: &SP_DEVINFO_DATA, key: &DEVPROPKEY, buf: &mut [u8]) -> Option<(DEVPROPTYPE, u32)> {
    let mut ty = DEVPROPTYPE(0);
    let mut need = 0u32;
    unsafe {
        SetupDiGetDevicePropertyW(set, info, key, &mut ty, Some(buf), Some(&mut need), 0).ok()?;
    }
    Some((ty, need))
}

fn prop_string(set: HDEVINFO, info: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<String> {
    let mut buf = [0u8; 1024];
    let (ty, n) = read_device_property(set, info, key, &mut buf)?;
    if ty != DEVPROP_TYPE_STRING || n < 2 {
        return None;
    }
    let bytes = &buf[..(n as usize).min(buf.len())];
    let u16s: Vec<u16> = bytes.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    let s = crate::util::from_wide(&u16s);
    (!s.trim().is_empty()).then(|| s.trim().to_string())
}

fn prop_bool(set: HDEVINFO, info: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<bool> {
    let mut buf = [0u8; 8];
    let (ty, n) = read_device_property(set, info, key, &mut buf)?;
    if n == 0 {
        return None;
    }
    if ty == DEVPROP_TYPE_BOOLEAN || ty == DEVPROP_TYPE_BYTE {
        return Some(buf[0] != 0);
    }
    if ty == DEVPROP_TYPE_UINT32 && n >= 4 {
        return Some(u32::from_le_bytes(buf[..4].try_into().ok()?) != 0);
    }
    None
}

fn prop_u8(set: HDEVINFO, info: &SP_DEVINFO_DATA, key: &DEVPROPKEY) -> Option<u8> {
    let mut buf = [0u8; 8];
    let (ty, n) = read_device_property(set, info, key, &mut buf)?;
    if n == 0 {
        return None;
    }
    if ty == DEVPROP_TYPE_BYTE {
        return Some(buf[0]);
    }
    if ty == DEVPROP_TYPE_UINT32 && n >= 4 {
        let v = u32::from_le_bytes(buf[..4].try_into().ok()?);
        return (v <= 100).then_some(v as u8);
    }
    None
}

fn is_service_node(name: &str) -> bool {
    name.starts_with("Bluetooth LE Generic Attribute Service")
        || name.starts_with("Device Information Service")
        || name.starts_with("Generic Access Profile")
        || name.starts_with("Generic Attribute Profile")
        || name.ends_with("Avrcp Transport")
}

fn clean_name(raw: &str) -> String {
    let mut s = raw.trim();
    for suf in [" Avrcp Transport", " AVRCP Transport", " A2DP Source", " Hands-Free"] {
        if let Some(t) = s.strip_suffix(suf) {
            s = t.trim();
        }
    }
    if s.starts_with("Bluetooth LE Generic Attribute Service")
        || s.starts_with("Device Information Service")
        || s.starts_with("Generic Access Profile")
        || s.starts_with("Generic Attribute Profile")
    {
        return String::new();
    }
    s.to_string()
}

fn scan_class(guid: &GUID, out: &mut BTreeMap<String, BtDevice>) {
    unsafe {
        let Ok(set) = SetupDiGetClassDevsW(Some(guid), PCWSTR::null(), None, DIGCF_PRESENT) else { return };
        let mut i = 0u32;
        loop {
            let mut info = SP_DEVINFO_DATA { cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInfo(set, i, &mut info).is_err() {
                break;
            }
            i += 1;
            let Some(addr) = prop_string(set, &info, &KEY_BT_ADDRESS).map(|s| s.to_ascii_lowercase()) else { continue };
            let battery = prop_u8(set, &info, &KEY_BATTERY_LEVEL).filter(|b| *b <= 100);
            let raw = prop_string(set, &info, &KEY_FRIENDLY_NAME).unwrap_or_default();
            // Node con GATT/Avrcp chỉ là dịch vụ/transport — bóc hậu tố để lấy tên thiết bị thật
            let name = clean_name(&raw);
            if name.is_empty() {
                continue;
            }
            let mut st = CM_DEVNODE_STATUS_FLAGS(0);
            let mut prob = CM_PROB(0);
            let started = CM_Get_DevNode_Status(&mut st, &mut prob, info.DevInst, 0).0 == 0 && (st.0 & DN_STARTED.0) != 0;
            // IsConnected là tín hiệu kết nối thật; DN_STARTED chỉ dự phòng khi Windows không có thuộc tính
            let connected = prop_bool(set, &info, &KEY_IS_CONNECTED).unwrap_or(started);
            let e = out.entry(addr.clone()).or_insert_with(|| BtDevice { addr, name: String::new(), battery: None, charging: false, connected: false });
            if connected {
                e.connected = true;
            }
            // ưu tiên tên thiết bị thật (ngắn, không phải node dịch vụ) hơn tên node con
            if e.name.is_empty() || battery.is_some() || (name.len() < e.name.len() && is_service_node(&e.name)) {
                e.name = name;
            }
            if battery.is_some() {
                e.battery = battery;
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
}

/// Các thiết bị Bluetooth đang kết nối có/không có mức pin (chỉ đọc PnP, không ghi lịch sử).
pub fn list() -> Vec<BtDevice> {
    let mut map = BTreeMap::new();
    scan_class(&GUID_BLUETOOTH_CLASS, &mut map);
    scan_class(&GUID_MEDIA_CLASS, &mut map);
    let mut v: Vec<BtDevice> = map
        .into_values()
        .filter(|d| !d.name.is_empty())
        .map(|mut d| {
            if d.name.is_empty() {
                d.name = "Thiết bị Bluetooth".into();
            }
            d
        })
        .collect();
    // thiết bị có pin lên trước, rồi theo tên
    v.sort_by(|a, b| b.battery.is_some().cmp(&a.battery.is_some()).then(a.name.to_lowercase().cmp(&b.name.to_lowercase())));
    v
}

fn load_file(path: &Path) -> History {
    let mut h: History = std::fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(s.trim_start_matches('\u{feff}')).ok())
        .unwrap_or_default();
    h.version = 1;
    h
}

fn save_file(path: &Path, h: &History) {
    if let Some(d) = path.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    let tmp = path.with_extension("json.tmp");
    if let Ok(s) = serde_json::to_string(h) {
        if std::fs::write(&tmp, s).is_ok() {
            let _ = std::fs::rename(&tmp, path);
        }
    }
}

/// Ghi snapshot pin vào lịch sử (thêm mẫu khi giá trị đổi hoặc đã quá 10 phút), giữ 7 ngày.
/// Trả về true nếu lịch sử có thay đổi (chỉ ghi file khi cần).
fn record_into(h: &mut History, devs: &[BtDevice], now: u64, path: Option<&Path>) -> bool {
    let cutoff = now.saturating_sub(RETAIN_MS);
    let mut dirty = false;
    for d in devs {
        let Some(pct) = d.battery.filter(|b| *b <= 100) else { continue };
        if d.addr.is_empty() {
            continue;
        }
        let r = h.devices.entry(d.addr.to_ascii_lowercase()).or_default();
        if !d.name.is_empty() && r.name != d.name {
            r.name = d.name.clone();
            dirty = true;
        }
        let last = r.samples.last();
        let need = match last {
            None => true,
            Some(s) => s.pct != pct || now.saturating_sub(s.t) >= SAMPLE_EVERY_MS,
        };
        if need {
            r.samples.push(Sample { t: now, pct });
            dirty = true;
        }
        let before = r.samples.len();
        r.samples.retain(|s| s.t >= cutoff);
        if r.samples.len() > MAX_SAMPLES {
            let cut = r.samples.len() - MAX_SAMPLES;
            r.samples.drain(..cut);
        }
        if r.samples.len() != before {
            dirty = true;
        }
    }
    // cắt mẫu quá 7 ngày của mọi thiết bị (kể cả thiết bị không cắm lúc này) rồi bỏ thiết bị rỗng
    for r in h.devices.values_mut() {
        let before = r.samples.len();
        r.samples.retain(|s| s.t >= cutoff);
        if r.samples.len() > MAX_SAMPLES {
            let cut = r.samples.len() - MAX_SAMPLES;
            r.samples.drain(..cut);
        }
        if r.samples.len() != before {
            dirty = true;
        }
    }
    let devices_before = h.devices.len();
    h.devices.retain(|_, r| !r.samples.is_empty());
    if h.devices.len() != devices_before {
        dirty = true;
    }
    if dirty {
        if let Some(p) = path {
            save_file(p, h);
        }
    }
    dirty
}

/// Đọc lại các thiết bị Bluetooth, ghi snapshot pin vào lịch sử và trả danh sách hiện tại.
pub fn sample() -> Vec<BtDevice> {
    let devs = list();
    let path = history_path();
    let mut lock = HIST.lock().unwrap();
    let h = lock.get_or_insert_with(|| load_file(&path));
    record_into(h, &devs, now_ms(), Some(&path));
    devs
}

/// Lịch sử pin của một thiết bị (cũ → mới), không đọc file nếu đã nạp.
pub fn history(addr: &str) -> Vec<Sample> {
    let path = history_path();
    let mut lock = HIST.lock().unwrap();
    let h = lock.get_or_insert_with(|| load_file(&path));
    h.devices.get(&addr.to_ascii_lowercase()).map(|r| r.samples.clone()).unwrap_or_default()
}

/// Toàn bộ lịch sử (tên + mẫu) cho giao diện.
pub fn history_all() -> History {
    let path = history_path();
    let mut lock = HIST.lock().unwrap();
    lock.get_or_insert_with(|| load_file(&path)).clone()
}

/// Chạy nền: cứ `every_secs` giây đọc pin, ghi lịch sử rồi báo giao diện qua `Event::Bluetooth`.
pub fn spawn_watch(every_secs: u64) {
    let every = every_secs.max(5);
    let _ = std::thread::Builder::new().name("synk-bt-pin".into()).spawn(move || loop {
        let devs = sample();
        crate::sink::emit(crate::sink::Event::Bluetooth(devs));
        std::thread::sleep(std::time::Duration::from_secs(every));
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmp(name: &str) -> PathBuf {
        let p = std::env::temp_dir().join(format!("synk-bt-{name}-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&p);
        p
    }

    #[test]
    fn history_dedupes_and_persists() {
        let path = tmp("hist");
        let mut h = History::default();
        let d = BtDevice { addr: "aabbccddeeff".into(), name: "Chuột".into(), battery: Some(80), charging: false, connected: true };
        record_into(&mut h, &[d.clone()], 1_000_000, Some(&path));
        // cùng giá trị, chưa quá 10 phút → không thêm mẫu
        record_into(&mut h, &[d.clone()], 1_000_000 + 60_000, Some(&path));
        assert_eq!(h.devices["aabbccddeeff"].samples.len(), 1);
        // đổi giá trị → thêm
        let mut d2 = d.clone();
        d2.battery = Some(79);
        record_into(&mut h, &[d2], 1_000_000 + 120_000, Some(&path));
        assert_eq!(h.devices["aabbccddeeff"].samples.len(), 2);
        let loaded = load_file(&path);
        assert_eq!(loaded.devices["aabbccddeeff"].name, "Chuột");
        assert_eq!(loaded.devices["aabbccddeeff"].samples.last().unwrap().pct, 79);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn history_prunes_old() {
        let mut h = History::default();
        let d = BtDevice { addr: "112233445566".into(), name: "Tai nghe".into(), battery: Some(50), charging: false, connected: true };
        record_into(&mut h, &[d.clone()], 10_000_000, None);
        let mut d2 = d;
        d2.battery = Some(40);
        record_into(&mut h, &[d2], 10_000_000 + RETAIN_MS + 1000, None);
        let s = &h.devices["112233445566"].samples;
        assert_eq!(s.len(), 1);
        assert_eq!(s[0].pct, 40);
    }

    /// Kiểm tra trên máy thật: `cargo test -p synk-core doc_bluetooth -- --ignored --nocapture`
    #[test]
    #[ignore]
    fn doc_bluetooth() {
        for d in list() {
            println!("{} {} {:?}", d.addr, d.name, d.battery);
        }
    }
}
