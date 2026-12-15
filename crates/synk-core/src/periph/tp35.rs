//! DAC TP35 Pro (EPZ / Walkplay, USB 3302:43E6) — giao thức ở `docs\tp35-giao-thuc.md`.
//! Gói 64 byte qua output / input report: `[report ID 0x4B, 0x80 = đọc, mã lệnh, tham số…]`, trả `[ID, 0x80, mã, dữ liệu…]`.
//!
//! EQ ghi vào RAM. Chỉ save_flash và reset_eq tác động bộ nhớ lâu dài.
use super::tp35_eq as eq;
const BAND_DELAY_MS: u64 = 5;

use std::time::{Duration, Instant};

use windows::core::PCWSTR;
use windows::Win32::Foundation::{CloseHandle, GENERIC_READ, GENERIC_WRITE, HANDLE, WAIT_OBJECT_0};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Threading::{CreateEventW, WaitForSingleObject};
use windows::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};

use super::hid::{self, HidIface};

pub const VID: u16 = 0x3302;
pub const PID: u16 = 0x43E6;
/// TP35 (bản thường) dùng VID/PID 2FC6:F092 nhưng chỉ có HID consumer control (không có kênh vendor 64 byte).
pub const VID_TP35: u16 = 0x2FC6;
pub const PID_TP35: u16 = 0xF092;
/// Các cặp VID/PID mở kênh Walkplay HID 64 byte (chỉ TP35 Pro).
pub const IDS: [(u16, u16); 1] = [(VID, PID)];
const REPORT_ID: u8 = 0x4B;
const READ: u8 = 0x80;
const LEN: usize = 64;

struct H(HANDLE);
impl Drop for H {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

pub struct Dac {
    h: H,
    ev: H,
    pub iface: HidIface,
}

/// Gói đọc: `[0x4B, 0x80, mã, tham số…]` đủ 64 byte.
pub fn read_packet(cmd: u8, args: &[u8]) -> [u8; LEN] {
    let mut p = [0u8; LEN];
    p[0] = REPORT_ID;
    p[1] = READ;
    p[2] = cmd;
    let n = args.len().min(LEN - 3);
    p[3..3 + n].copy_from_slice(&args[..n]);
    p
}

/// Chuỗi ASCII từ `data[from..]` tới byte 0 đầu tiên.
fn ascii(data: &[u8], from: usize) -> Option<String> {
    let s: Vec<u8> = data.get(from..)?.iter().take_while(|&&b| b != 0).copied().collect();
    (!s.is_empty() && s.iter().all(|b| b.is_ascii_graphic() || *b == b' ')).then(|| String::from_utf8_lossy(&s).into_owned())
}

impl Dac {
    pub fn open() -> Result<Dac, String> {
        let iface = IDS
            .iter()
            .flat_map(|&(v, p)| hid::list(Some(v)).into_iter().filter(move |i| i.pid == p))
            .find(|i| i.output_len as usize == LEN)
            .ok_or("không thấy TP35 (3302:43E6 / 2FC6:F092, output 64 byte)")?;
        let w: Vec<u16> = iface.path.encode_utf16().chain(Some(0)).collect();
        let h = unsafe {
            CreateFileW(
                PCWSTR(w.as_ptr()),
                (GENERIC_READ | GENERIC_WRITE).0,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                None,
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                None,
            )
        }
        .map_err(|e| format!("mở TP35 lỗi: {}", crate::util::err_text(&e)))?;
        let ev = unsafe { CreateEventW(None, true, false, None) }.map_err(|e| e.to_string())?;
        Ok(Dac { h: H(h), ev: H(ev), iface })
    }

    /// Chờ 1 thao tác overlapped tối đa `ms`; hết giờ thì huỷ. Trả số byte.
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

    /// Gửi lệnh đọc `cmd`, chờ gói trả `[ID, 0x80, cmd, …]` (bỏ qua gói khác, vd phím âm lượng). Trả phần sau `cmd`.
    pub fn query(&self, cmd: u8, args: &[u8]) -> Result<Vec<u8>, String> {
        let pkt = read_packet(cmd, args);
        let mut ov = OVERLAPPED {
            hEvent: self.ev.0,
            ..Default::default()
        };
        let r = unsafe { WriteFile(self.h.0, Some(&pkt), None, Some(&mut ov)) };
        self.wait(&mut ov, r, 500).map_err(|e| format!("gửi lệnh {cmd:02X} lỗi: {e}"))?;
        let deadline = Instant::now() + Duration::from_millis(800);
        while Instant::now() < deadline {
            let mut buf = [0u8; LEN];
            let mut ov = OVERLAPPED {
                hEvent: self.ev.0,
                ..Default::default()
            };
            let r = unsafe { ReadFile(self.h.0, Some(&mut buf), None, Some(&mut ov)) };
            let left = deadline.saturating_duration_since(Instant::now()).as_millis() as u32;
            let n = self.wait(&mut ov, r, left.max(1)).map_err(|e| format!("đọc trả lời {cmd:02X}: {e}"))? as usize;
            if n >= 3 && buf[1] == READ && buf[2] == cmd {
                return Ok(buf[3..n].to_vec());
            }
        }
        Err(format!("lệnh {cmd:02X}: không có trả lời"))
    }

    /// Gửi 1 gói ghi (36 byte dữ liệu, chưa có report ID) và chờ gửi xong.
    fn write_raw(&self, data: &[u8]) -> Result<(), String> {
        let mut pkt = [0u8; LEN];
        pkt[0] = REPORT_ID;
        let n = data.len().min(LEN - 1);
        pkt[1..1 + n].copy_from_slice(&data[..n]);
        let mut ov = OVERLAPPED {
            hEvent: self.ev.0,
            ..Default::default()
        };
        let r = unsafe { WriteFile(self.h.0, Some(&pkt), None, Some(&mut ov)) };
        self.wait(&mut ov, r, 500).map(|_| ()).map_err(|e| format!("ghi EQ lỗi: {e}"))
    }

    /// Áp 1 mẫu EQ dựng sẵn (id 1..=8): 10 gói băng tần rồi gói chốt, y như web Walkplay.
    pub fn apply_preset(&self, id: u8) -> Result<(), String> {
        self.apply_bands(&eq::preset_bands(id).ok_or("không có mẫu EQ này")?, id)
    }

    pub fn apply_bands(&self, bands: &[eq::EqBand], preset_id: u8) -> Result<(), String> {
        if bands.len() != 10 {
            return Err("TP35 cần đúng 10 băng tần".into());
        }
        if let Some(i) = bands.iter().position(|&b| !eq::fits_q30(b)) {
            return Err(format!("Băng {} vượt giới hạn Q30, hãy giảm mức tăng hoặc Q", i + 1));
        }
        for (i, &b) in bands.iter().enumerate() {
            self.write_raw(&eq::band_packet(i as u8, b, preset_id))?;
            std::thread::sleep(Duration::from_millis(BAND_DELAY_MS));
        }
        self.write_raw(&eq::commit_packet(0))
    }

    pub fn save_flash(&self, slot: u8) -> Result<(), String> {
        self.write_raw(&eq::save_flash_packet(slot))
    }
    /// Xoá EQ đã lưu trên máy.
    pub fn reset_eq(&self) -> Result<(), String> {
        self.write_raw(&eq::reset_eq_packet())
    }
    pub fn set_preamp(&self, db: f32) -> Result<(), String> {
        self.write_raw(&eq::preamp_packet(db))
    }
    pub fn read_preamp(&self) -> Option<f32> {
        let d = self.query(3, &[1]).ok()?;
        Some(i16::from_le_bytes(d.get(1..3)?.try_into().ok()?) as f32 / 256.)
    }

    /// Phiên bản firmware, vd "1.7" (lệnh 0C, ASCII từ byte thứ 2 của phần dữ liệu).
    pub fn firmware(&self) -> Result<String, String> {
        let d = self.query(0x0C, &[])?;
        ascii(&d, 1).ok_or_else(|| format!("trả lời firmware lạ: {d:02X?}"))
    }

    /// Bộ lọc DAC đang chọn (lệnh 11).
    pub fn filter_id(&self) -> Option<u8> {
        self.query(0x11, &[]).ok().and_then(|d| d.get(1).copied())
    }

    /// Chọn bộ lọc DAC (mã 1..5 = FAST-LL, FAST-PC, SLOW-LL, SLOW-PC, NON-OS).
    /// Theo giao thức Walkplay; đổi bộ lọc làm codec cấu hình lại ~700 ms nên chờ trước khi ghi tiếp.
    pub fn set_filter(&self, id: u8) -> Result<(), String> {
        if !(1..=5).contains(&id) {
            return Err("mã bộ lọc DAC phải trong 1..5".into());
        }
        self.write_raw(&[1, 0x11, 1, id])?;
        std::thread::sleep(Duration::from_millis(700));
        Ok(())
    }

    /// Gain micro ADC (−15…+15 dB) — lệnh 0x02 (16-bit signed × 32767/15).
    pub fn set_mic_gain(&self, db: f32) -> Result<(), String> {
        let [lo, hi] = mic_gain_bytes(db);
        self.write_raw(&[1, 0x02, 2, lo, hi])
    }

    pub fn mic_gain(&self) -> Option<f32> {
        let d = self.query(0x02, &[]).ok()?;
        let at = |i: usize| -> Option<f32> {
            let raw = u16::from_le_bytes([*d.get(i)?, *d.get(i + 1)?]);
            let signed = raw as i16 as f32;
            let db = signed * 15. / 32767.;
            (db >= -15.1 && db <= 15.1).then_some(db)
        };
        at(1).or_else(|| at(0))
    }

    /// Bật/tắt lọc ồn ENC (lệnh 0x1B).
    pub fn set_denoise(&self, on: bool) -> Result<(), String> {
        self.write_raw(&[1, 0x1B, 1, u8::from(on)])
    }
    pub fn denoise(&self) -> Option<bool> {
        let d = self.query(0x1B, &[]).ok()?;
        d.get(1).or_else(|| d.first()).map(|b| *b != 0)
    }

    /// Cân bằng trái/phải: `bal` −10…+10 (dương = lệch phải). Trim thiết bị 0…127, mỗi bậc = 12.
    pub fn set_balance(&self, bal: i32) -> Result<(), String> {
        let bal = bal.clamp(-10, 10);
        let units = (bal.abs() * 12).min(127) as u8;
        let pkts: [&[u8]; 2] = if bal < 0 {
            // lệch trái = giảm kênh phải
            [&[1, 0x16, 4, 1, 0, units, 0], &[1, 0x16, 4, 0, 0, 0, 0]]
        } else if bal > 0 {
            // lệch phải = giảm kênh trái
            [&[1, 0x16, 4, 1, 0, 0, 0], &[1, 0x16, 4, 0, 0, units, 0]]
        } else {
            [&[1, 0x16, 4, 0, 1, 0, 0], &[1, 0x16, 4, 0, 0, 0, 0]]
        };
        for p in pkts {
            self.write_raw(p)?;
            std::thread::sleep(Duration::from_millis(10));
        }
        Ok(())
    }
}

/// Mã hoá gain micro −15…+15 dB → 2 byte little-endian theo giao thức Walkplay.
pub fn mic_gain_bytes(db: f32) -> [u8; 2] {
    let db = db.clamp(-15., 15.);
    let raw: u16 = if db >= 15. {
        32767
    } else if db <= -15. {
        32769
    } else {
        (db * 32767. / 15.).round() as i16 as u16
    };
    raw.to_le_bytes()
}

#[derive(Debug, Clone, serde::Serialize, Default)]
pub struct DacInfo {
    pub firmware: Option<String>,
    pub filter_id: Option<u8>,
    pub preamp_db: Option<f32>,
    pub mic_gain_db: Option<f32>,
    pub denoise: Option<bool>,
}

pub fn read_info() -> Result<DacInfo, String> {
    let d = Dac::open()?;
    Ok(DacInfo {
        firmware: Some(d.firmware()?),
        filter_id: d.filter_id(),
        preamp_db: d.read_preamp(),
        mic_gain_db: d.mic_gain(),
        denoise: d.denoise(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_and_firmware_parse() {
        let p = read_packet(0x0C, &[]);
        assert_eq!(&p[..4], &[0x4B, 0x80, 0x0C, 0x00]);
        assert_eq!(p.len(), 64);
        // trả lời thật (nhật ký web 08/12): 80 0C 00 31 2E 37 00… → phần sau mã lệnh = 00 31 2E 37
        assert_eq!(ascii(&[0x00, 0x31, 0x2E, 0x37, 0x00, 0x00], 1).as_deref(), Some("1.7"));
        assert_eq!(ascii(&[0x00, 0x00], 1), None);
    }

    #[test]
    fn mic_gain_encoding() {
        assert_eq!(mic_gain_bytes(15.), [0xFF, 0x7F]);
        assert_eq!(mic_gain_bytes(0.), [0x00, 0x00]);
        assert_eq!(mic_gain_bytes(-10.), [0xAB, 0xAA]);
        assert_eq!(mic_gain_bytes(-15.), [0x01, 0x80]);
        assert_eq!(mic_gain_bytes(99.), mic_gain_bytes(15.));
    }

    #[test]
    #[ignore]
    fn doc_tp35_live() {
        for (v, p) in IDS {
            for i in hid::list(Some(v)).into_iter().filter(|i| i.pid == p) {
                println!("HID {:04X}:{:04X} mi={:?} col={:?} usage={:04X}:{:04X} in={} out={} feat={} path={}", i.vid, i.pid, i.mi, i.col, i.usage_page, i.usage, i.input_len, i.output_len, i.feature_len, i.path);
            }
        }
        match Dac::open().and_then(|d| Ok((d.iface.path.clone(), d.firmware(), d.filter_id(), d.read_preamp(), d.mic_gain(), d.denoise()))) {
            Ok((path, fw, filter, preamp, mic, enc)) => println!("OPEN {path}\nfw={fw:?} filter={filter:?} preamp={preamp:?} mic={mic:?} enc={enc:?}"),
            Err(e) => println!("OPEN ERR {e}"),
        }
    }

    #[test]
    #[ignore]
    fn ghi_thu_custom_eq() {
        let mut bands = eq::flat_bands();
        bands[1].gain = -3.;
        Dac::open().unwrap().apply_bands(&bands, 0).unwrap();
    }

    /// Ghi THẬT vào DAC: `cargo test -p synk-core ghi_thu_standard -- --ignored`
    #[test]
    #[ignore]
    fn ghi_thu_standard() {
        let d = Dac::open().expect("mở DAC");
        d.apply_preset(1).expect("áp Standard");
        println!("đã áp Standard, filter = {:?}", d.filter_id());
    }
}
