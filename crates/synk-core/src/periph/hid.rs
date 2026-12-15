//! Liệt kê giao diện HID (chuột, mic, DAC… mỗi thiết bị USB có thể có nhiều giao diện / collection).
//!
//! Chỉ mở thiết bị với quyền 0 (hỏi thông tin) để đọc VID/PID, tên, độ dài report — không chiếm thiết bị,
//! không làm phiền Synapse hay web hãng đang dùng nó. Gửi/nhận report: mở lại với quyền đọc+ghi (`open_rw`).

use std::mem::size_of;

use serde::Serialize;
use windows::core::PCWSTR;
use windows::Win32::Devices::DeviceAndDriverInstallation::*;
use windows::Win32::Devices::HumanInterfaceDevice::*;
use windows::Win32::Foundation::{GENERIC_READ, GENERIC_WRITE};

use crate::util::{from_wide, open_path, Handle};

#[derive(Debug, Clone, Serialize)]
pub struct HidIface {
    /// Đường dẫn thiết bị (`\\?\hid#vid_1532&pid_00c1&mi_00#...`).
    pub path: String,
    pub vid: u16,
    pub pid: u16,
    pub rev: u16,
    /// Số giao diện USB (`mi_XX` trong đường dẫn), None nếu thiết bị chỉ có 1 giao diện.
    pub mi: Option<u8>,
    /// Số collection (`col0X`), None nếu không có.
    pub col: Option<u8>,
    pub usage_page: u16,
    pub usage: u16,
    pub input_len: u16,
    pub output_len: u16,
    pub feature_len: u16,
    pub product: String,
    pub manufacturer: String,
}

impl HidIface {
    /// "Vendor-defined" (0xFF00–0xFFFF): kênh lệnh riêng của hãng — nơi phần mềm hãng nói chuyện với thiết bị.
    pub fn vendor_defined(&self) -> bool {
        self.usage_page >= 0xFF00
    }

    pub fn usage_text(&self) -> String {
        let name = match (self.usage_page, self.usage) {
            (0x01, 0x02) => "mouse",
            (0x01, 0x06) => "keyboard",
            (0x01, 0x80) => "system control",
            (0x0C, 0x01) => "consumer control",
            (p, _) if p >= 0xFF00 => "vendor-defined",
            _ => "",
        };
        format!("{:04X}:{:04X} {name}", self.usage_page, self.usage).trim_end().to_string()
    }
}

/// `mi_02` / `col03` trong đường dẫn thiết bị.
fn path_num(path: &str, key: &str) -> Option<u8> {
    let low = path.to_ascii_lowercase();
    let i = low.find(key)? + key.len();
    u8::from_str_radix(low.get(i..i + 2)?, if key == "mi_" { 16 } else { 10 }).ok()
}

fn hid_string(h: &Handle, f: unsafe fn(windows::Win32::Foundation::HANDLE, *mut core::ffi::c_void, u32) -> bool) -> String {
    let mut buf = [0u16; 256];
    let ok = unsafe { f(h.0, buf.as_mut_ptr() as *mut _, (buf.len() * 2) as u32) };
    if ok {
        from_wide(&buf)
    } else {
        String::new()
    }
}

fn describe(path: String) -> Option<HidIface> {
    let h = open_path(&path, 0).ok()?;
    let mut attr = HIDD_ATTRIBUTES { Size: size_of::<HIDD_ATTRIBUTES>() as u32, ..Default::default() };
    if !unsafe { HidD_GetAttributes(h.0, &mut attr) } {
        return None;
    }
    let mut caps = HIDP_CAPS::default();
    let mut pp = PHIDP_PREPARSED_DATA::default();
    if unsafe { HidD_GetPreparsedData(h.0, &mut pp) } {
        unsafe {
            let _ = HidP_GetCaps(pp, &mut caps);
            let _ = HidD_FreePreparsedData(pp);
        }
    }
    Some(HidIface {
        mi: path_num(&path, "mi_"),
        col: path_num(&path, "col"),
        vid: attr.VendorID,
        pid: attr.ProductID,
        rev: attr.VersionNumber,
        usage_page: caps.UsagePage,
        usage: caps.Usage,
        input_len: caps.InputReportByteLength,
        output_len: caps.OutputReportByteLength,
        feature_len: caps.FeatureReportByteLength,
        product: hid_string(&h, HidD_GetProductString),
        manufacturer: hid_string(&h, HidD_GetManufacturerString),
        path,
    })
}

/// Mọi giao diện HID đang cắm. `filter_vid`: chỉ lấy hãng này (None = tất cả).
pub fn list(filter_vid: Option<u16>) -> Vec<HidIface> {
    let mut out = Vec::new();
    unsafe {
        let guid = HidD_GetHidGuid();
        let Ok(set) = SetupDiGetClassDevsW(Some(&guid), PCWSTR::null(), None, DIGCF_PRESENT | DIGCF_DEVICEINTERFACE)
        else {
            return out;
        };
        let mut i = 0;
        loop {
            let mut did =
                SP_DEVICE_INTERFACE_DATA { cbSize: size_of::<SP_DEVICE_INTERFACE_DATA>() as u32, ..Default::default() };
            if SetupDiEnumDeviceInterfaces(set, None, &guid, i, &mut did).is_err() {
                break;
            }
            i += 1;
            let mut buf = vec![0u64; 512];
            let det = buf.as_mut_ptr() as *mut SP_DEVICE_INTERFACE_DETAIL_DATA_W;
            (*det).cbSize = size_of::<SP_DEVICE_INTERFACE_DETAIL_DATA_W>() as u32;
            if SetupDiGetDeviceInterfaceDetailW(set, &did, Some(det), (buf.len() * 8) as u32, None, None).is_err() {
                continue;
            }
            let path = PCWSTR(std::ptr::addr_of!((*det).DevicePath) as *const u16).to_string().unwrap_or_default();
            // Lọc theo VID ngay trên đường dẫn để khỏi mở thiết bị của hãng khác.
            if let Some(v) = filter_vid {
                if !path.to_ascii_lowercase().contains(&format!("vid_{v:04x}")) {
                    continue;
                }
            }
            if let Some(d) = describe(path) {
                out.push(d);
            }
        }
        let _ = SetupDiDestroyDeviceInfoList(set);
    }
    out.sort_by(|a, b| (a.vid, a.pid, a.mi, a.col).cmp(&(b.vid, b.pid, b.mi, b.col)));
    out
}

/// Mở để gửi / nhận report. Collection chuột / bàn phím bị Windows giữ độc quyền (mở đọc+ghi → lỗi 5),
/// nhưng feature report (HidD_SetFeature / HidD_GetFeature) vẫn chạy với handle quyền 0 → thử cách đó sau.
pub fn open_rw(path: &str) -> windows::core::Result<Handle> {
    open_path(path, (GENERIC_READ | GENERIC_WRITE).0).or_else(|_| open_path(path, 0))
}

pub fn set_feature(h: &Handle, buf: &[u8]) -> bool {
    unsafe { HidD_SetFeature(h.0, buf.as_ptr() as *const _, buf.len() as u32) }
}

/// `buf[0]` phải là report ID trước khi gọi.
pub fn get_feature(h: &Handle, buf: &mut [u8]) -> bool {
    unsafe { HidD_GetFeature(h.0, buf.as_mut_ptr() as *mut _, buf.len() as u32) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interface_and_collection_from_path() {
        let p = r"\\?\HID#VID_1532&PID_00C1&MI_01&Col03#8&4ad10b7&0&0002#{4d1e55b2-f16f-11cf-88cb-001111000030}";
        assert_eq!(path_num(p, "mi_"), Some(1));
        assert_eq!(path_num(p, "col"), Some(3));
        assert_eq!(path_num(r"\\?\hid#vid_3302&pid_43e6#7&53f8d17", "mi_"), None);
    }
}
