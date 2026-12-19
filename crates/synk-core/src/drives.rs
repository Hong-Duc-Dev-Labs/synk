//! Liệt kê ổ: tên, serial, dung lượng, loại bus (lấy từ probe, gọn lại cho app).

use serde::Serialize;
use windows::core::PCWSTR;
use windows::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, GetDriveTypeW, GetLogicalDrives, GetVolumeInformationW};
use windows::Win32::System::Ioctl::{IOCTL_STORAGE_QUERY_PROPERTY, StorageDeviceProperty};

use crate::util::*;

#[derive(Serialize, Clone, Debug)]
pub struct Drive {
    pub letter: char,
    pub label: String,
    pub fs: String,
    pub total: u64,
    pub free: u64,
    pub vendor: String,
    pub product: String,
    pub serial: String,
    pub bus: String,
    /// ổ USB / tháo rời được (đối tượng của S.ynk)
    pub usb: bool,
    /// ổ chứa Windows
    pub system: bool,
    /// chính sách tháo của Windows (devices::removal_policy) — chỉ điền khi quét `list()`
    pub policy: Option<u32>,
}

impl Drive {
    /// ổ lưu trữ ngoài / rời được (USB, thẻ SD/MMC…) — đối tượng cắm/rút trong tab Thiết bị
    pub fn removable(&self) -> bool {
        !self.system
            && (self.usb
                || self.bus.eq_ignore_ascii_case("USB")
                || self.bus.eq_ignore_ascii_case("SD")
                || self.bus.eq_ignore_ascii_case("MMC"))
    }
}

/// Các ổ lưu trữ ngoài đang cắm (USB / thẻ nhớ), giữ nguyên thứ tự chữ cái ổ.
pub fn storage(list: &[Drive]) -> Vec<Drive> {
    list.iter().filter(|d| d.removable()).cloned().collect()
}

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

/// Bitmask ổ hiện có (không đọc gì từ ổ, gọi mỗi nhịp được).
pub fn mask() -> u32 {
    unsafe { GetLogicalDrives() }
}

/// Dung lượng trống/tổng của 1 ổ (syscall rẻ, dùng cho widget cập nhật mỗi giây).
pub fn free(letter: char) -> Option<(u64, u64)> {
    let root = wide(&format!("{}:\\", letter.to_ascii_uppercase()));
    let (mut free, mut total) = (0u64, 0u64);
    unsafe { GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), Some(&mut free), Some(&mut total), None).ok()? };
    (total > 0).then_some((free, total))
}

fn system_letter() -> char {
    std::env::var("SystemDrive").ok().and_then(|s| s.chars().next()).unwrap_or('C').to_ascii_uppercase()
}

/// Đọc thông tin 1 ổ. Chỉ nhận ổ cố định / tháo rời (bỏ CD, ổ mạng, RAM disk).
pub fn info(letter: char) -> Option<Drive> {
    let root = wide(&format!("{}:\\", letter));
    let dtype = unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) };
    if dtype != 2 && dtype != 3 {
        return None;
    }
    let mut d = Drive {
        letter,
        label: String::new(),
        fs: String::new(),
        total: 0,
        free: 0,
        vendor: String::new(),
        product: String::new(),
        serial: String::new(),
        bus: String::new(),
        usb: dtype == 2,
        system: letter == system_letter(),
        policy: None,
    };
    unsafe {
        let mut name = [0u16; 261];
        let mut fs = [0u16; 261];
        if GetVolumeInformationW(PCWSTR(root.as_ptr()), Some(&mut name), None, None, None, Some(&mut fs)).is_ok() {
            d.label = from_wide(&name);
            d.fs = from_wide(&fs);
        }
        let (mut free, mut total) = (0u64, 0u64);
        if GetDiskFreeSpaceExW(PCWSTR(root.as_ptr()), Some(&mut free), Some(&mut total), None).is_ok() {
            d.total = total;
            d.free = free;
        }
    }
    if let Ok(h) = open_volume(letter, 0) {
        let mut out = vec![0u8; 1024];
        if ioctl(&h, IOCTL_STORAGE_QUERY_PROPERTY, &prop_query(StorageDeviceProperty.0), &mut out).is_ok() {
            d.vendor = cstr_at(&out, u32_at(&out, 12) as usize);
            d.product = cstr_at(&out, u32_at(&out, 16) as usize);
            d.serial = cstr_at(&out, u32_at(&out, 24) as usize);
            let bus = u32_at(&out, 28);
            d.bus = bus_text(bus).to_string();
            if bus == 7 {
                d.usb = true;
            }
        }
    }
    if d.system {
        d.usb = false;
    }
    Some(d)
}

pub fn list() -> Vec<Drive> {
    let m = mask();
    let mut v: Vec<Drive> = (0..26u8).filter(|i| m & (1 << i) != 0).filter_map(|i| info((b'A' + i) as char)).collect();
    for d in &mut v {
        d.policy = crate::devices::disk_policy(d.letter);
    }
    v
}

/// Ổ S.ynk theo dõi: ổ USB đã chọn theo serial (nếu còn cắm), không thì ổ USB đầu tiên.
pub fn pick_target(list: &[Drive]) -> Option<char> {
    let sel = crate::drive_stats::selected_serial();
    if let Some(ser) = sel {
        if let Some(d) = list.iter().find(|d| d.usb && d.total > 0 && !d.serial.trim().is_empty() && d.serial.trim().eq_ignore_ascii_case(&ser)) {
            return Some(d.letter);
        }
    }
    list.iter().find(|d| d.usb && d.total > 0).map(|d| d.letter)
}
