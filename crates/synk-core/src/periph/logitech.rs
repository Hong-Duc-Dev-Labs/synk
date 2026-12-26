//! Chuột Logitech (MX Master 3…) qua đầu thu Unifying / Bolt: giao thức HID++ 2.0, chỉ đọc (pin, DPI, tên).
//! Gói dài: `[0x11, chỉ số thiết bị 1..6, chỉ số tính năng, (hàm<<4)|swid, tham số…]` đủ 20 byte, qua giao diện
//! vendor-defined (FF00) của đầu thu. Không ghi gì vào chuột.

use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::hid;

pub const VID: u16 = 0x046D;
/// Unifying C52B, Bolt C548, Lightspeed C539/C53A… (đầu thu có giao diện HID++ dài 20 byte).
pub const RECEIVERS: &[u16] = &[0xC52B, 0xC548, 0xC547, 0xC534, 0xC539, 0xC53A, 0xC52F];
const LEN: usize = 20;
const SWID: u8 = 0x07;

#[derive(Debug, Clone, Default)]
pub struct LogiInfo {
    pub name: String,
    pub battery: Option<u8>,
    pub charging: bool,
    pub dpi: Option<u16>,
    /// firmware (tính năng 0x0003, chỉ đọc), vd. "RBM16.00"
    pub fw: Option<String>,
    /// Easy-Switch (0x1814; đổi kênh bằng `set_host`): (số máy, máy đang dùng 1-based)
    pub hosts: Option<(u8, u8)>,
    /// SmartShift (0x2110 / 0x2111, chỉ đọc): (chế độ bánh xe 1 tự do · 2 từng nấc, ngưỡng tự nhả 1–50, 255 = luôn nấc)
    pub shift: Option<(u8, u8)>,
    /// chỉ số thiết bị trên đầu thu (1..6, 0xFF = cắm thẳng)
    pub idx: u8,
}

struct H(HANDLE);
impl Drop for H {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

struct Rx {
    h: H,
    ev: H,
}

impl Rx {
    fn open(pid: u16) -> Result<Rx, String> {
        let ifs = hid::list(Some(VID));
        let i = ifs
            .iter()
            .filter(|i| i.pid == pid && i.vendor_defined())
            .find(|i| i.output_len as usize == LEN)
            .ok_or("đầu thu không có giao diện HID++ dài")?;
        let w: Vec<u16> = i.path.encode_utf16().chain(Some(0)).collect();
        let h = unsafe {
            CreateFileW(PCWSTR(w.as_ptr()), (GENERIC_READ | GENERIC_WRITE).0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, FILE_FLAG_OVERLAPPED, None)
        }
        .map_err(|e| format!("mở đầu thu lỗi: {}", crate::util::err_text(&e)))?;
        let ev = unsafe { CreateEventW(None, true, false, None) }.map_err(|e| e.to_string())?;
        Ok(Rx { h: H(h), ev: H(ev) })
    }

    fn wait(&self, ov: &mut OVERLAPPED, started: windows::core::Result<()>, ms: u32) -> Result<u32, String> {
        if let Err(e) = started {
            if e.code() != windows::Win32::Foundation::ERROR_IO_PENDING.to_hresult() {
                return Err(crate::util::err_text(&e));
            }
        }
        unsafe {
            if WaitForSingleObject(self.ev.0, ms) != WAIT_OBJECT_0 {
                let _ = CancelIoEx(self.h.0, Some(ov));
                let mut n = 0;
                let _ = GetOverlappedResult(self.h.0, ov, &mut n, true);
                return Err("hết giờ".into());
            }
            let mut n = 0;
            GetOverlappedResult(self.h.0, ov, &mut n, false).map_err(|e| crate::util::err_text(&e))?;
            Ok(n)
        }
    }

    /// Gọi hàm `func` của tính năng ở chỉ số `fi` trên thiết bị `dev`; trả tham số trả lời (16 byte) hoặc lỗi.
    fn call(&self, dev: u8, fi: u8, func: u8, args: &[u8], ms: u64) -> Result<[u8; 16], String> {
        let mut p = [0u8; LEN];
        p[0] = 0x11;
        p[1] = dev;
        p[2] = fi;
        p[3] = (func << 4) | SWID;
        let n = args.len().min(16);
        p[4..4 + n].copy_from_slice(&args[..n]);
        let mut ov = OVERLAPPED { hEvent: self.ev.0, ..Default::default() };
        let r = unsafe { WriteFile(self.h.0, Some(&p), None, Some(&mut ov)) };
        self.wait(&mut ov, r, 500).map_err(|e| format!("gửi HID++ lỗi: {e}"))?;
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            let mut b = [0u8; LEN];
            let mut ov = OVERLAPPED { hEvent: self.ev.0, ..Default::default() };
            let r = unsafe { ReadFile(self.h.0, Some(&mut b), None, Some(&mut ov)) };
            let left = end.saturating_duration_since(Instant::now()).as_millis() as u32;
            let Ok(got) = self.wait(&mut ov, r, left.max(1)) else { break };
            if got < 5 || b[1] != dev {
                continue;
            }
            // lỗi HID++ 1.0: [0x11, dev, 0x8F, fi, sub, code]; HID++ 2.0: [0x11, dev, 0xFF, fi, func|swid, code]
            if (b[2] == 0x8F || b[2] == 0xFF) && b[3] == fi {
                return Err(format!("thiết bị báo lỗi {:02X}", b[5]));
            }
            if b[2] == fi && b[3] == ((func << 4) | SWID) {
                let mut out = [0u8; 16];
                out.copy_from_slice(&b[4..20]);
                return Ok(out);
            }
        }
        Err("không trả lời".into())
    }

    /// Chỉ số tính năng cho `id` (0 = không có).
    fn feature(&self, dev: u8, id: u16) -> Option<u8> {
        let r = self.call(dev, 0, 0, &id.to_be_bytes(), 600).ok()?;
        (r[0] != 0).then_some(r[0])
    }
}

/// Chỉ hỏi pin của chuột ở vị trí `dev`: (phần trăm, đang sạc). None nếu chuột không trả lời.
pub fn read_battery(pid: u16, dev: u8) -> Option<(u8, bool)> {
    let rx = Rx::open(pid).ok()?;
    if let Some(fi) = rx.feature(dev, 0x1004) {
        let r = rx.call(dev, fi, 1, &[], 600).ok()?;
        return Some((r[0].min(100), matches!(r[2], 1 | 2 | 3)));
    }
    let fi = rx.feature(dev, 0x1000)?;
    let r = rx.call(dev, fi, 0, &[], 600).ok()?;
    Some((r[0].min(100), matches!(r[2], 1 | 2 | 3 | 4)))
}

/// Đọc chuột đầu tiên đang kết nối với đầu thu `pid`.
pub fn read_info(pid: u16) -> Result<LogiInfo, String> {
    let rx = Rx::open(pid)?;
    let mut last = String::from("chưa thấy chuột nào đang bật");
    for dev in 1..=6u8 {
        // ping IRoot (hàm 1) để biết chuột đang bật: trả lời [ver, ver, echo]
        match rx.call(dev, 0, 1, &[0, 0, 0x5A], 500) {
            Ok(_) => {}
            Err(e) => {
                last = e;
                continue;
            }
        }
        let mut info = LogiInfo { idx: dev, ..Default::default() };
        if let Some(fi) = rx.feature(dev, 0x0005) {
            if let Ok(c) = rx.call(dev, fi, 0, &[], 500) {
                let n = c[0] as usize;
                let mut s = Vec::new();
                while s.len() < n.min(40) {
                    match rx.call(dev, fi, 1, &[s.len() as u8], 500) {
                        Ok(r) => {
                            let take: Vec<u8> = r.iter().take_while(|&&b| b != 0).copied().collect();
                            if take.is_empty() {
                                break;
                            }
                            s.extend(take);
                        }
                        Err(_) => break,
                    }
                }
                info.name = String::from_utf8_lossy(&s).into_owned();
            }
        }
        if let Some(fi) = rx.feature(dev, 0x1004) {
            // Unified Battery: GetStatus (hàm 1) → [phần trăm, mức, trạng thái]
            if let Ok(r) = rx.call(dev, fi, 1, &[], 600) {
                info.battery = Some(r[0].min(100));
                info.charging = matches!(r[2], 1 | 2 | 3);
            }
        } else if let Some(fi) = rx.feature(dev, 0x1000) {
            if let Ok(r) = rx.call(dev, fi, 0, &[], 600) {
                info.battery = Some(r[0].min(100));
                info.charging = matches!(r[2], 1 | 2 | 3 | 4);
            }
        }
        if let Some(fi) = rx.feature(dev, 0x2201) {
            if let Ok(r) = rx.call(dev, fi, 1, &[0], 600) {
                let d = u16::from_be_bytes([r[1], r[2]]);
                if d > 0 {
                    info.dpi = Some(d);
                }
            }
        }
        // firmware: tính năng 0x0003 — hàm 0 = số thực thể, hàm 1 = thông tin thực thể (loại 0 = firmware chính)
        if let Some(fi) = rx.feature(dev, 0x0003) {
            if let Ok(c) = rx.call(dev, fi, 0, &[], 500) {
                for e in 0..c[0].min(8) {
                    if let Ok(r) = rx.call(dev, fi, 1, &[e], 500) {
                        if r[0] == 0 {
                            let n: String = r[1..4].iter().filter(|b| b.is_ascii_alphanumeric()).map(|&b| b as char).collect();
                            info.fw = Some(format!("{n}{:02X}.{:02X}", r[4], r[5]));
                            break;
                        }
                    }
                }
            }
        }
        // Easy-Switch: số máy ghép + máy đang dùng
        if let Some(fi) = rx.feature(dev, 0x1814) {
            if let Ok(r) = rx.call(dev, fi, 0, &[], 500) {
                if r[0] > 0 && r[0] <= 6 {
                    info.hosts = Some((r[0], r[1].saturating_add(1)));
                }
            }
        }
        // SmartShift (chỉ đọc chế độ hiện tại)
        let shift = rx.feature(dev, 0x2111).map(|fi| (fi, 1u8)).or_else(|| rx.feature(dev, 0x2110).map(|fi| (fi, 0u8)));
        if let Some((fi, f)) = shift {
            if let Ok(r) = rx.call(dev, fi, f, &[], 500) {
                if matches!(r[0], 1 | 2) {
                    info.shift = Some((r[0], r[1]));
                }
            }
        }
        if info.name.is_empty() {
            info.name = "Chuột Logitech".into();
        }
        return Ok(info);
    }
    Err(last)
}

/// 1.0.8 — Easy-Switch: chuyển chuột `dev` (qua đầu thu `pid`) sang kênh `host` (0-based).
/// HID++ 0x1814 hàm 1 = setCurrentHost. Chuột rời máy này ngay nên thường không kịp trả lời → coi như xong.
pub fn set_host(pid: u16, dev: u8, host: u8) -> Result<(), String> {
    let rx = Rx::open(pid)?;
    let fi = rx.feature(dev, 0x1814).ok_or("chuột không có Easy-Switch")?;
    let (n, now) = rx.call(dev, fi, 0, &[], 500).map(|r| (r[0], r[1]))?;
    if host >= n {
        return Err(format!("kênh {} chưa ghép máy nào", host + 1));
    }
    if host == now {
        return Ok(());
    }
    match rx.call(dev, fi, 1, &[host], 400) {
        Ok(_) => Ok(()),
        Err(e) if e == "không trả lời" => Ok(()),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    #[ignore]
    fn doc_thu() {
        for p in super::RECEIVERS {
            if super::hid::list(Some(super::VID)).iter().any(|i| i.pid == *p) {
                for i in super::hid::list(Some(super::VID)).iter().filter(|i| i.pid == *p) {
                    println!("{:?} {} in{} out{}", i.mi, i.usage_text(), i.input_len, i.output_len);
                }
                println!("{p:04X}: {:?}", super::read_info(*p));
            }
        }
    }
}
