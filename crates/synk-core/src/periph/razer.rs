//! Chuột Razer qua kênh lệnh feature report 90 byte (định dạng gói đã được cộng đồng công bố; mã viết riêng).
//!
//! Gói: [0] trạng thái · [1] transaction id · [2..4] số gói còn lại (BE) · [4] loại giao thức · [5] độ dài dữ liệu ·
//! [6] nhóm lệnh · [7] mã lệnh · [8..88] tham số · [88] CRC = XOR byte 2..88 · [89] dự trữ.
//! Trên Windows gửi kèm report ID 0 ở đầu → 91 byte. Trạng thái trả về: 2 = được, 1 = bận, 3 = lỗi, 4 = hết giờ, 5 = không hỗ trợ.
//!
//! Lệnh đọc: pin, DPI, mức DPI, polling, firmware. Lệnh ghi (người dùng duyệt 08/12): DPI, mức DPI, polling — mỗi lệnh
//! kiểm tra giới hạn trước khi gửi và ĐỌC LẠI để xác nhận (`WriteError::NotApplied` nếu chuột trả "được" mà giá trị không đổi).
//! Không có lệnh ghi firmware / macro / phím — các thứ đó để Synapse.

use std::time::Duration;

use serde::Serialize;

use super::hid::{self, HidIface};
use crate::util::Handle;

pub const VID: u16 = 0x1532;
const REPORT_LEN: usize = 90;
/// Transaction id thử lần lượt: chuột đời mới (Viper V3 Pro…) dùng 0x1F; đời cũ 0xFF / 0x3F.
const TRANSACTION_IDS: [u8; 3] = [0x1F, 0xFF, 0x3F];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Status {
    Ok,
    Busy,
    Failed,
    Timeout,
    NotSupported,
    Other(u8),
}

impl Status {
    fn from(b: u8) -> Self {
        match b {
            2 => Status::Ok,
            1 => Status::Busy,
            3 => Status::Failed,
            4 => Status::Timeout,
            5 => Status::NotSupported,
            x => Status::Other(x),
        }
    }
}

/// Dựng gói 90 byte (chưa có report ID).
pub fn build(transaction: u8, class: u8, id: u8, size: u8, args: &[u8]) -> [u8; REPORT_LEN] {
    let mut r = [0u8; REPORT_LEN];
    r[1] = transaction;
    r[5] = size;
    r[6] = class;
    r[7] = id;
    r[8..8 + args.len().min(80)].copy_from_slice(&args[..args.len().min(80)]);
    r[88] = crc(&r);
    r
}

pub fn crc(r: &[u8; REPORT_LEN]) -> u8 {
    r[2..88].iter().fold(0, |a, b| a ^ b)
}

#[derive(Debug, Clone, Serialize)]
pub struct Reply {
    pub status: Status,
    pub transaction: u8,
    pub class: u8,
    pub id: u8,
    pub args: Vec<u8>,
}

/// Một kênh lệnh đã mở tới chuột.
pub struct Mouse {
    h: Handle,
    pub iface: HidIface,
    transaction: u8,
}

/// Hiệu ứng đèn phần cứng Razer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum LightFx {
    Off,
    Static([u8; 3]),
    /// thở 1 màu / 2 màu
    Breath([u8; 3], Option<[u8; 3]>),
    Spectrum,
    /// (sang phải, tốc độ 1 nhanh … 255 chậm)
    Wave(bool, u8),
    Starlight(u8, [u8; 3]),
}

impl Mouse {
    /// Tìm giao diện có feature report 91 byte của chuột `pid` và dò transaction id bằng lệnh đọc firmware.
    pub fn open(pid: u16) -> Result<Mouse, String> {
        let cands: Vec<HidIface> =
            hid::list(Some(VID)).into_iter().filter(|i| i.pid == pid && i.feature_len as usize == REPORT_LEN + 1).collect();
        if cands.is_empty() {
            return Err(format!("không thấy kênh lệnh 91 byte của chuột Razer PID {pid:04X}"));
        }
        let mut last = String::new();
        for iface in cands {
            let h = match hid::open_rw(&iface.path) {
                Ok(h) => h,
                Err(e) => {
                    last = format!("mở {} lỗi: {}", iface.path, crate::util::err_text(&e));
                    continue;
                }
            };
            let mut m = Mouse { h, iface, transaction: 0 };
            for t in TRANSACTION_IDS {
                m.transaction = t;
                if let Ok(r) = m.query(0x00, 0x81, 0x02, &[]) {
                    if r.status == Status::Ok {
                        return Ok(m);
                    }
                    last = format!("transaction {t:#04X}: {:?}", r.status);
                }
            }
        }
        Err(format!("chuột không trả lời lệnh đọc ({last})"))
    }

    pub fn transaction(&self) -> u8 {
        self.transaction
    }

    /// Gửi 1 lệnh, đọc trả lời (thử lại khi chuột báo bận — chuột không dây hay bận khi đang ngủ / Synapse đang hỏi).
    pub fn query(&self, class: u8, id: u8, size: u8, args: &[u8]) -> Result<Reply, String> {
        let pkt = build(self.transaction, class, id, size, args);
        let mut out = [0u8; REPORT_LEN + 1];
        out[1..].copy_from_slice(&pkt);
        for attempt in 0..6 {
            if !hid::set_feature(&self.h, &out) {
                return Err(format!("gửi lệnh {class:02X}:{id:02X} lỗi: {}", windows::core::Error::from_win32()));
            }
            std::thread::sleep(Duration::from_millis(if attempt == 0 { 4 } else { 20 }));
            let mut inp = [0u8; REPORT_LEN + 1];
            if !hid::get_feature(&self.h, &mut inp) {
                return Err(format!("đọc trả lời {class:02X}:{id:02X} lỗi: {}", windows::core::Error::from_win32()));
            }
            let r = &inp[1..];
            let reply = Reply {
                status: Status::from(r[0]),
                transaction: r[1],
                class: r[6],
                id: r[7],
                args: r[8..8 + (r[5] as usize).min(80)].to_vec(),
            };
            // Trả lời phải đúng lệnh vừa gửi; sai lệnh (của Synapse) hoặc bận → hỏi lại.
            let mine = reply.class == class && reply.id == id;
            if reply.status != Status::Busy && mine {
                return Ok(reply);
            }
        }
        Err(format!("lệnh {class:02X}:{id:02X}: chuột bận / trả lời lệnh khác sau 6 lần"))
    }

    fn ok(&self, class: u8, id: u8, size: u8, args: &[u8]) -> Option<Vec<u8>> {
        self.query(class, id, size, args).ok().filter(|r| r.status == Status::Ok).map(|r| r.args)
    }

    /// "1.03.00"
    pub fn firmware(&self) -> Option<String> {
        let a = self.ok(0x00, 0x81, 0x02, &[])?;
        Some(format!("{}.{:02}", a.first()?, a.get(1)?))
    }

    /// Pin 0–100 %.
    pub fn battery(&self) -> Option<u8> {
        let a = self.ok(0x07, 0x80, 0x02, &[])?;
        Some(((*a.get(1)? as u32 * 100 + 127) / 255) as u8)
    }

    pub fn charging(&self) -> Option<bool> {
        let a = self.ok(0x07, 0x84, 0x02, &[])?;
        Some(*a.get(1)? != 0)
    }

    /// DPI đang dùng (x, y).
    pub fn dpi(&self) -> Option<(u16, u16)> {
        let a = self.ok(0x04, 0x85, 0x07, &[0x01])?;
        Some((u16::from_be_bytes([*a.get(1)?, *a.get(2)?]), u16::from_be_bytes([*a.get(3)?, *a.get(4)?])))
    }

    /// Các mức DPI (stage) đã lưu: (stage đang chọn, [(x, y)…]).
    pub fn dpi_stages(&self) -> Option<(u8, Vec<(u16, u16)>)> {
        let a = self.ok(0x04, 0x86, 0x26, &[0x01])?;
        let active = *a.get(1)?;
        let count = (*a.get(2)? as usize).min(5);
        let mut stages = Vec::new();
        for i in 0..count {
            let o = 3 + i * 7; // [id, xH, xL, yH, yL, 0, 0]
            let x = u16::from_be_bytes([*a.get(o + 1)?, *a.get(o + 2)?]);
            let y = u16::from_be_bytes([*a.get(o + 3)?, *a.get(o + 4)?]);
            stages.push((x, y));
        }
        Some((active, stages))
    }

    /// Như `dpi_stages` nhưng giữ id từng mức (cần cho lệnh ghi): (mức đang chọn, [(id, x, y)…]).
    pub fn dpi_stages_raw(&self) -> Option<(u8, Vec<(u8, u16, u16)>)> {
        let a = self.ok(0x04, 0x86, 0x26, &[0x01])?;
        let count = (*a.get(2)? as usize).min(5);
        let mut v = Vec::new();
        for i in 0..count {
            let o = 3 + i * 7;
            v.push((*a.get(o)?, u16::from_be_bytes([*a.get(o + 1)?, *a.get(o + 2)?]), u16::from_be_bytes([*a.get(o + 3)?, *a.get(o + 4)?])));
        }
        Some((*a.get(1)?, v))
    }

    fn write(&self, class: u8, id: u8, size: u8, args: &[u8]) -> Result<(), WriteError> {
        let r = self.query(class, id, size, args).map_err(WriteError::Device)?;
        if r.status == Status::Ok {
            Ok(())
        } else {
            Err(WriteError::Device(format!("lệnh {class:02X}:{id:02X} trả {:?}", r.status)))
        }
    }

    /// 1.0.15 — đèn Razer (ma trận mở rộng, lớp 0x0F): hiệu ứng phần cứng cho cả dải LED (varstore 1, led 0).
    /// Seiren V3 Chroma, chuột có đèn… cùng họ lệnh với Synapse / OpenRGB. Lỗi thì trả mã trạng thái thiết bị.
    pub fn set_light(&self, fx: LightFx) -> Result<(), WriteError> {
        let mut a: Vec<u8> = vec![0x01, 0x00];
        match fx {
            LightFx::Off => a.extend([0x00, 0x00, 0x00, 0x00]),
            LightFx::Static(c) => a.extend([0x01, 0x00, 0x00, 0x01, c[0], c[1], c[2]]),
            LightFx::Breath(c, c2) => match c2 {
                Some(d) => a.extend([0x02, 0x02, 0x00, 0x02, c[0], c[1], c[2], d[0], d[1], d[2]]),
                None => a.extend([0x02, 0x01, 0x00, 0x01, c[0], c[1], c[2]]),
            },
            LightFx::Spectrum => a.extend([0x03, 0x00, 0x00, 0x00]),
            LightFx::Wave(right, speed) => a.extend([0x04, if right { 0x01 } else { 0x02 }, speed, 0x00]),
            LightFx::Starlight(speed, c) => a.extend([0x07, 0x00, speed, 0x01, c[0], c[1], c[2]]),
        }
        self.write(0x0F, 0x02, a.len() as u8, &a)
    }

    /// Độ sáng đèn 0…255 (ma trận mở rộng).
    pub fn set_brightness(&self, v: u8) -> Result<(), WriteError> {
        self.write(0x0F, 0x04, 0x03, &[0x01, 0x00, v])
    }

    /// Đặt DPI đang dùng (không đổi các mức đã lưu; bấm nút DPI trên chuột sẽ về mức đã lưu).
    pub fn set_dpi(&self, x: u16, y: u16) -> Result<(), WriteError> {
        check_dpi(x)?;
        check_dpi(y)?;
        let (bx, by) = (x.to_be_bytes(), y.to_be_bytes());
        self.write(0x04, 0x05, 0x07, &[0x01, bx[0], bx[1], by[0], by[1], 0, 0])?;
        match self.dpi() {
            Some(d) if d == (x, y) => Ok(()),
            d => Err(WriteError::NotApplied(format!("đọc lại DPI = {d:?}"))),
        }
    }

    /// Ghi các mức DPI + mức đang chọn vào bộ nhớ chuột. `stages`: (id, x, y) — lấy id từ `dpi_stages_raw`.
    pub fn set_dpi_stages(&self, active: u8, stages: &[(u8, u16, u16)]) -> Result<(), WriteError> {
        let args = stages_args(active, stages)?;
        self.write(0x04, 0x06, 0x26, &args)?;
        match self.dpi_stages_raw() {
            Some((a, s)) if a == active && s == stages => Ok(()),
            got => Err(WriteError::NotApplied(format!("đọc lại mức DPI = {got:?}"))),
        }
    }

    /// Đặt polling rate (lệnh đời mới 00:40, arg0 = 0 như lệnh đọc 00:C0).
    pub fn set_polling_hz(&self, hz: u32) -> Result<(), WriteError> {
        let code = polling_code(hz)?;
        self.write(0x00, 0x40, 0x02, &[0x00, code])?;
        std::thread::sleep(Duration::from_millis(60)); // chuột đổi tốc độ USB, chờ chút rồi đọc lại
        match self.polling_hz() {
            Some(h) if h == hz => Ok(()),
            h => Err(WriteError::NotApplied(format!("đọc lại polling = {h:?} Hz"))),
        }
    }

    /// Polling rate (Hz). Lệnh đời mới 00:C0 (size 2, arg0 = 0) trả [0, mã] — đo trên Viper V3 Pro 08/12:
    /// mã 0x08 = 1000 Hz. Không được thì thử lệnh cũ 00:85 (≤ 1000 Hz; Viper V3 Pro báo NotSupported).
    pub fn polling_hz(&self) -> Option<u32> {
        if let Some(a) = self.ok(0x00, 0xC0, 0x02, &[0x00]) {
            let hz = match a.get(1)? {
                0x01 => 8000,
                0x02 => 4000,
                0x04 => 2000,
                0x08 => 1000,
                0x10 => 500,
                0x40 => 125,
                _ => 0,
            };
            if hz > 0 {
                return Some(hz);
            }
        }
        let a = self.ok(0x00, 0x85, 0x01, &[])?;
        match a.first()? {
            0x01 => Some(1000),
            0x02 => Some(500),
            0x08 => Some(125),
            _ => None,
        }
    }
}

/// Giới hạn DPI của Viper V3 Pro (cảm biến Focus Pro 35K, bước 1 DPI theo Synapse; dưới 100 Synapse không cho).
pub const DPI_MIN: u16 = 100;
pub const DPI_MAX: u16 = 35000;
/// Polling rate hợp lệ (Hz) và mã gửi cho lệnh 00:40 / 00:C0. 2000–8000 Hz cần đầu thu HyperPolling hoặc cắm dây.
pub const POLLING: [(u32, u8); 6] = [(8000, 0x01), (4000, 0x02), (2000, 0x04), (1000, 0x08), (500, 0x10), (125, 0x40)];

#[derive(Debug, Clone, PartialEq)]
pub enum WriteError {
    /// Giá trị ngoài giới hạn — chưa gửi gì.
    OutOfRange(String),
    /// Lỗi kênh HID / chuột từ chối (trạng thái khác "được").
    Device(String),
    /// Chuột trả "được" nhưng đọc lại không thấy giá trị mới (vd Synapse ghi đè, hoặc chuột không hỗ trợ mức đó).
    NotApplied(String),
}

impl std::fmt::Display for WriteError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WriteError::OutOfRange(s) => write!(f, "ngoài giới hạn: {s}"),
            WriteError::Device(s) => write!(f, "chuột từ chối: {s}"),
            WriteError::NotApplied(s) => write!(f, "đã gửi nhưng chưa áp dụng: {s}"),
        }
    }
}

pub fn check_dpi(d: u16) -> Result<(), WriteError> {
    if (DPI_MIN..=DPI_MAX).contains(&d) {
        Ok(())
    } else {
        Err(WriteError::OutOfRange(format!("DPI {d} (cho phép {DPI_MIN}–{DPI_MAX})")))
    }
}

pub fn polling_code(hz: u32) -> Result<u8, WriteError> {
    POLLING.iter().find(|p| p.0 == hz).map(|p| p.1).ok_or_else(|| {
        WriteError::OutOfRange(format!("{hz} Hz (cho phép {})", POLLING.iter().map(|p| p.0.to_string()).collect::<Vec<_>>().join(", ")))
    })
}

/// Tham số lệnh ghi mức DPI 04:06: [lưu vào bộ nhớ chuột, mức đang chọn (đếm từ 1), số mức, rồi mỗi mức 7 byte
/// [id, xH, xL, yH, yL, 0, 0]]. `ids` giữ nguyên id chuột đã báo khi đọc.
pub fn stages_args(active: u8, stages: &[(u8, u16, u16)]) -> Result<Vec<u8>, WriteError> {
    if stages.is_empty() || stages.len() > 5 {
        return Err(WriteError::OutOfRange(format!("{} mức DPI (cho phép 1–5)", stages.len())));
    }
    if active == 0 || active as usize > stages.len() {
        return Err(WriteError::OutOfRange(format!("mức đang chọn {active} (cho phép 1–{})", stages.len())));
    }
    let mut a = vec![0x01, active, stages.len() as u8];
    for &(id, x, y) in stages {
        check_dpi(x)?;
        check_dpi(y)?;
        let (x, y) = (x.to_be_bytes(), y.to_be_bytes());
        a.extend_from_slice(&[id, x[0], x[1], y[0], y[1], 0, 0]);
    }
    Ok(a)
}

#[derive(Debug, Clone, Serialize, Default)]
pub struct MouseInfo {
    pub transaction: u8,
    pub firmware: Option<String>,
    pub battery: Option<u8>,
    pub charging: Option<bool>,
    pub dpi: Option<(u16, u16)>,
    pub dpi_stage: Option<u8>,
    pub dpi_stages: Vec<(u16, u16)>,
    /// id từng mức (cần khi ghi `set_dpi_stages` để giữ đúng slot)
    pub dpi_stage_ids: Vec<u8>,
    pub polling_hz: Option<u32>,
}

/// Đọc mọi thông tin hiện có của chuột `pid`.
pub fn read_info(pid: u16) -> Result<MouseInfo, String> {
    Ok(info(&Mouse::open(pid)?))
}

/// Đọc thông tin qua kênh đã mở (dùng lại sau lệnh ghi, khỏi mở + dò transaction lần nữa).
pub fn info(m: &Mouse) -> MouseInfo {
    let raw = m.dpi_stages_raw();
    MouseInfo {
        transaction: m.transaction(),
        firmware: m.firmware(),
        battery: m.battery(),
        charging: m.charging(),
        dpi: m.dpi(),
        dpi_stage: raw.as_ref().map(|s| s.0),
        dpi_stages: raw.as_ref().map(|(_, v)| v.iter().map(|s| (s.1, s.2)).collect()).unwrap_or_default(),
        dpi_stage_ids: raw.as_ref().map(|(_, v)| v.iter().map(|s| s.0).collect()).unwrap_or_default(),
        polling_hz: m.polling_hz(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_layout_and_crc() {
        let r = build(0x1F, 0x04, 0x85, 0x07, &[0x01]);
        assert_eq!((r[0], r[1], r[5], r[6], r[7], r[8]), (0, 0x1F, 0x07, 0x04, 0x85, 0x01));
        // CRC = XOR byte 2..88 = 0x07 ^ 0x04 ^ 0x85 ^ 0x01
        assert_eq!(r[88], 0x07 ^ 0x04 ^ 0x85 ^ 0x01);
        assert_eq!(r[89], 0);
    }

    #[test]
    fn write_limits() {
        assert!(check_dpi(100).is_ok() && check_dpi(35000).is_ok());
        assert!(check_dpi(99).is_err() && check_dpi(35001).is_err());
        assert_eq!(polling_code(1000), Ok(0x08));
        assert!(polling_code(250).is_err());
        let a = stages_args(2, &[(1, 800, 800), (2, 1600, 1500)]).unwrap();
        assert_eq!(a, vec![1, 2, 2, 1, 0x03, 0x20, 0x03, 0x20, 0, 0, 2, 0x06, 0x40, 0x05, 0xDC, 0, 0]);
        assert!(stages_args(3, &[(1, 800, 800)]).is_err(), "mức chọn vượt số mức");
        assert!(stages_args(1, &[(1, 50, 800)]).is_err(), "DPI quá thấp");
        assert!(stages_args(1, &[]).is_err());
    }

    #[test]
    fn status_codes() {
        assert_eq!(Status::from(2), Status::Ok);
        assert_eq!(Status::from(5), Status::NotSupported);
        assert_eq!(Status::from(9), Status::Other(9));
    }
}
