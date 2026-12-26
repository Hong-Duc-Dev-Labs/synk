//! Lõi chụp màn hình (port từ capture.rs của 0.9.0, không dính giao diện): chụp màn hình ảo bằng GDI → RGBA,
//! cắt vùng, ghi PNG vào thư mục lưu, đặt clipboard (PNG + DIB), thư viện ảnh / video, dọn file cũ.

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use serde::Serialize;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{GlobalFree, HANDLE, RECT};
use windows::Win32::Graphics::Gdi::*;
use windows::Win32::System::DataExchange::{CloseClipboard, EmptyClipboard, OpenClipboard, RegisterClipboardFormatW, SetClipboardData};
use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
use windows::Win32::UI::WindowsAndMessaging::*;

use crate::settings::{save_dir, setting};
use crate::util::wide;

/// Ảnh chụp: RGBA từ trên xuống; `x`,`y` = góc trên-trái màn hình ảo.
pub struct Shot {
    pub px: Vec<u8>,
    pub w: i32,
    pub h: i32,
    pub x: i32,
    pub y: i32,
}

pub fn virt() -> (i32, i32, i32, i32) {
    unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) }
}

/// Chụp cả màn hình ảo (mọi màn).
pub fn grab() -> Option<Shot> {
    let (x, y, w, h) = virt();
    if w <= 0 || h <= 0 {
        return None;
    }
    unsafe {
        let screen = GetDC(None);
        let mem = CreateCompatibleDC(Some(screen));
        let bmp = CreateCompatibleBitmap(screen, w, h);
        let old = SelectObject(mem, bmp.into());
        let ok = BitBlt(mem, 0, 0, w, h, Some(screen), x, y, SRCCOPY | CAPTUREBLT).is_ok();
        let mut bi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER { biSize: 40, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() },
            ..Default::default()
        };
        let mut px = vec![0u8; (w * h * 4) as usize];
        let lines = GetDIBits(mem, bmp, 0, h as u32, Some(px.as_mut_ptr() as _), &mut bi, DIB_RGB_COLORS);
        SelectObject(mem, old);
        let _ = DeleteObject(bmp.into());
        let _ = DeleteDC(mem);
        ReleaseDC(None, screen);
        if !(ok && lines > 0) {
            return None;
        }
        let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).clamp(1, 8);
        let chunk = (px.len() / 4).div_ceil(n) * 4;
        std::thread::scope(|sc| {
            for part in px.chunks_mut(chunk.max(4)) {
                sc.spawn(move || {
                    for p in part.chunks_exact_mut(4) {
                        p.swap(0, 2); // BGRA → RGBA
                        p[3] = 255;
                    }
                });
            }
        });
        Some(Shot { px, w, h, x, y })
    }
}

/// Hình chữ nhật màn hình (tính từ góc màn hình ảo) của màn đang có con trỏ.
pub fn monitor_rect_at_cursor() -> (i32, i32, i32, i32) {
    unsafe {
        let mut pt = windows::Win32::Foundation::POINT::default();
        let _ = GetCursorPos(&mut pt);
        let m = MonitorFromPoint(pt, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut mi).as_bool() {
            let r: RECT = mi.rcMonitor;
            return (r.left, r.top, r.right - r.left, r.bottom - r.top);
        }
    }
    virt()
}

impl Shot {
    /// Cắt vùng (toạ độ tính từ góc trên-trái ảnh).
    pub fn crop(&self, x: i32, y: i32, w: i32, h: i32) -> Shot {
        let (x0, y0) = (x.clamp(0, self.w), y.clamp(0, self.h));
        let (x1, y1) = ((x + w).clamp(0, self.w), (y + h).clamp(0, self.h));
        let (cw, ch) = ((x1 - x0).max(1), (y1 - y0).max(1));
        let mut px = Vec::with_capacity((cw * ch * 4) as usize);
        for row in y0..(y0 + ch).min(self.h) {
            let s = ((row * self.w + x0) * 4) as usize;
            px.extend_from_slice(&self.px[s..s + (cw * 4) as usize]);
        }
        px.resize((cw * ch * 4) as usize, 0);
        Shot { px, w: cw, h: ch, x: self.x + x0, y: self.y + y0 }
    }
    pub fn png(&self) -> Result<Vec<u8>, String> {
        let mut out = Vec::new();
        let mut enc = png::Encoder::new(&mut out, self.w as u32, self.h as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.set_compression(png::Compression::Fast);
        enc.write_header().map_err(|e| e.to_string())?.write_image_data(&self.px).map_err(|e| e.to_string())?;
        Ok(out)
    }
    /// Đặt clipboard rồi ghi vào thư mục lưu (S.ynk_<ngày>_<giờ>.png). Trả đường dẫn file.
    /// Clipboard làm trước: ổ lưu vừa rút hay đầy thì ảnh vẫn dán được.
    pub fn save_and_copy(&self) -> Result<PathBuf, String> {
        let png = self.png()?;
        let copied = set_clipboard(&png, self.w as u32, self.h as u32, &self.px);
        let f = new_file();
        match (std::fs::write(&f, &png), copied) {
            (Ok(()), Ok(())) => Ok(f),
            (Ok(()), Err(e)) => Err(format!("đã lưu {} nhưng chưa chép được vào clipboard: {e}", f.display())),
            (Err(e), Ok(())) => Err(format!("ảnh đã nằm trong clipboard (dán được ngay) nhưng chưa lưu được vào {}: {e}", f.display())),
            (Err(e), Err(c)) => Err(format!("không lưu được ({e}) và không chép được ({c})")),
        }
    }
}

pub fn new_file() -> PathBuf {
    let t = crate::cleanup::chrono_now().replace(':', "-").replace(' ', "_");
    let dir = save_dir();
    let mut p = dir.join(format!("S.ynk_{t}.png"));
    let mut i = 2;
    while p.exists() {
        p = dir.join(format!("S.ynk_{t}_{i}.png"));
        i += 1;
    }
    p
}

/// Chép ảnh PNG đã lưu vào clipboard (từ thư viện).
pub fn copy_file(path: &Path) -> Result<(u32, u32), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (w, h, rgba) = decode_rgba(&bytes)?;
    set_clipboard(&bytes, w, h, &rgba)?;
    Ok((w, h))
}

fn decode_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    let mut dec = png::Decoder::new(std::io::Cursor::new(bytes));
    dec.set_transformations(png::Transformations::EXPAND);
    let mut r = dec.read_info().map_err(|e| e.to_string())?;
    let mut buf = vec![0u8; r.output_buffer_size().ok_or("ảnh quá lớn")?];
    let info = r.next_frame(&mut buf).map_err(|e| e.to_string())?;
    let rgba: Vec<u8> = match info.color_type {
        png::ColorType::Rgba => buf[..info.buffer_size()].to_vec(),
        png::ColorType::Rgb => buf[..info.buffer_size()].chunks_exact(3).flat_map(|p| [p[0], p[1], p[2], 255]).collect(),
        _ => return Err("kiểu ảnh chưa hỗ trợ".into()),
    };
    Ok((info.width, info.height, rgba))
}

/// A saved screenshot scaled down to at most `max_w` wide: (PNG bytes, original width, original height).
pub fn thumbnail(path: &Path, max_w: u32) -> Result<(Vec<u8>, u32, u32), String> {
    let bytes = std::fs::read(path).map_err(|e| e.to_string())?;
    let (w, h, rgba) = decode_rgba(&bytes)?;
    let (tw, th, px) = shrink(&rgba, w, h, max_w);
    let png = Shot { px, w: tw as i32, h: th as i32, x: 0, y: 0 }.png()?;
    Ok((png, w, h))
}

/// Box-average downscale; images already narrow enough are returned unchanged.
fn shrink(rgba: &[u8], w: u32, h: u32, max_w: u32) -> (u32, u32, Vec<u8>) {
    if w <= max_w || max_w == 0 {
        return (w, h, rgba.to_vec());
    }
    let tw = max_w;
    let th = ((h as u64 * tw as u64 / w as u64) as u32).max(1);
    let mut out = Vec::with_capacity((tw * th * 4) as usize);
    for y in 0..th as u64 {
        let (y0, y1) = (y * h as u64 / th as u64, ((y + 1) * h as u64 / th as u64).max(y * h as u64 / th as u64 + 1));
        for x in 0..tw as u64 {
            let (x0, x1) = (x * w as u64 / tw as u64, (x + 1) * w as u64 / tw as u64);
            let mut sum = [0u64; 4];
            for sy in y0..y1 {
                for sx in x0..x1 {
                    let i = ((sy * w as u64 + sx) * 4) as usize;
                    for c in 0..4 {
                        sum[c] += rgba[i + c] as u64;
                    }
                }
            }
            let n = (y1 - y0) * (x1 - x0);
            out.extend(sum.map(|s| (s / n) as u8));
        }
    }
    (tw, th, out)
}

/// `CF_HDROP` payload for one file: a `DROPFILES` header followed by a double-NUL terminated UTF-16 list.
fn hdrop(path: &str) -> Vec<u8> {
    let mut b = Vec::new();
    for v in [20u32, 0, 0, 0, 1] {
        b.extend_from_slice(&v.to_le_bytes()); // pFiles, pt.x, pt.y, fNC, fWide
    }
    for u in path.encode_utf16().chain([0, 0]) {
        b.extend_from_slice(&u.to_le_bytes());
    }
    b
}

/// A file of ours: inside the save folder, a picture or a video, and still there.
fn owned(path: &str) -> Result<&Path, String> {
    let p = Path::new(path);
    if !p.starts_with(save_dir()) || media_kind(p).is_none() || !p.exists() {
        return Err("Không thấy file trong thư mục của S.ynk".into());
    }
    Ok(p)
}

/// Put the file itself on the clipboard, so it can be pasted into a chat or a folder.
pub fn copy_as_file(path: &str) -> Result<(), String> {
    owned(path)?;
    let data = hdrop(path);
    unsafe {
        open_clipboard()?;
        let _ = EmptyClipboard();
        let ok = put(15, &data); // CF_HDROP
        let _ = CloseClipboard();
        if ok {
            Ok(())
        } else {
            Err("Không đặt được file vào bộ nhớ đệm".into())
        }
    }
}

/// Open Explorer with the file selected.
pub fn reveal(path: &str) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    owned(path)?;
    std::process::Command::new("explorer.exe").raw_arg(format!("/select,\"{path}\"")).spawn().map(|_| ()).map_err(|e| e.to_string())
}

unsafe fn open_clipboard() -> Result<(), String> {
    for _ in 0..10 {
        if OpenClipboard(None).is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(30));
    }
    Err("Clipboard đang bị app khác giữ".into())
}

fn set_clipboard(png: &[u8], w: u32, h: u32, rgba: &[u8]) -> Result<(), String> {
    unsafe {
        open_clipboard()?;
        let _ = EmptyClipboard();
        let row = (w * 4) as usize;
        let mut dib = Vec::with_capacity(40 + rgba.len());
        let hdr = BITMAPINFOHEADER { biSize: 40, biWidth: w as i32, biHeight: h as i32, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, biSizeImage: rgba.len() as u32, ..Default::default() };
        dib.extend_from_slice(std::slice::from_raw_parts(&hdr as *const _ as *const u8, 40));
        for y in (0..h as usize).rev() {
            for px in rgba[y * row..(y + 1) * row].chunks_exact(4) {
                dib.extend_from_slice(&[px[2], px[1], px[0], 255]);
            }
        }
        let bitmap = put(8, &dib); // CF_DIB
        let f = RegisterClipboardFormatW(PCWSTR(wide("PNG").as_ptr()));
        let as_png = f != 0 && put(f, png);
        let _ = CloseClipboard();
        if !bitmap && !as_png {
            return Err("Không đặt được ảnh vào bộ nhớ đệm".into());
        }
    }
    Ok(())
}
/// false = Windows did not take the data
unsafe fn put(fmt: u32, data: &[u8]) -> bool {
    let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, data.len()) else { return false };
    let p = GlobalLock(g);
    if p.is_null() {
        let _ = GlobalFree(Some(g));
        return false;
    }
    std::ptr::copy_nonoverlapping(data.as_ptr(), p as *mut u8, data.len());
    let _ = GlobalUnlock(g);
    // on success the system owns the block
    let ok = SetClipboardData(fmt, Some(HANDLE(g.0))).is_ok();
    if !ok {
        let _ = GlobalFree(Some(g));
    }
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hdrop_lists_one_wide_path() {
        let b = hdrop(r"C:\a b\ảnh.mp4");
        assert_eq!(&b[..4], &20u32.to_le_bytes());
        assert_eq!(&b[16..20], &1u32.to_le_bytes(), "wide flag");
        let w: Vec<u16> = b[20..].chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        assert_eq!(&w[w.len() - 2..], &[0, 0], "double terminator");
        assert_eq!(String::from_utf16(&w[..w.len() - 2]).unwrap(), r"C:\a b\ảnh.mp4");
    }

    #[test]
    fn shrink_averages_and_keeps_small_images() {
        // 4 × 2: left half black, right half white
        let row = [0, 0, 0, 255, 0, 0, 0, 255, 255, 255, 255, 255, 255, 255, 255, 255];
        let px: Vec<u8> = row.iter().chain(row.iter()).copied().collect();
        assert_eq!(shrink(&px, 4, 2, 2), (2, 1, vec![0, 0, 0, 255, 255, 255, 255, 255]));
        assert_eq!(shrink(&px, 4, 2, 8), (4, 2, px.clone()));
        let (w, h, out) = shrink(&vec![9u8; 1001 * 3 * 4], 1001, 3, 560);
        assert_eq!((w, h, out.len()), (560, 1, 560 * 4));
    }

    #[test]
    fn files_outside_the_save_folder_are_refused() {
        assert!(copy_as_file(r"C:\Windows\notepad.exe").is_err());
        assert!(reveal(r"C:\Windows\notepad.exe").is_err());
    }
}

/* ------------------------------ thư viện ------------------------------ */

#[derive(Serialize, Clone)]
pub struct HistItem {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    /// giây từ 1970
    pub time: u64,
    /// "img" | "vid"
    pub kind: &'static str,
}

pub fn media_kind(p: &Path) -> Option<&'static str> {
    match p.extension()?.to_string_lossy().to_ascii_lowercase().as_str() {
        "png" => Some("img"),
        "mp4" => Some("vid"),
        _ => None,
    }
}

pub fn history() -> Vec<HistItem> {
    let mut v: Vec<HistItem> = std::fs::read_dir(save_dir())
        .map(|rd| {
            rd.flatten()
                .filter_map(|e| {
                    let kind = media_kind(&e.path())?;
                    let m = e.metadata().ok()?;
                    let t = m.modified().ok()?.duration_since(SystemTime::UNIX_EPOCH).ok()?.as_secs();
                    Some(HistItem { path: e.path().display().to_string(), name: e.file_name().to_string_lossy().to_string(), bytes: m.len(), time: t, kind })
                })
                .collect()
        })
        .unwrap_or_default();
    v.sort_by(|a, b| b.time.cmp(&a.time));
    v.truncate(60);
    v
}

/// Mở ảnh / video bằng app mặc định (chỉ file trong thư mục lưu).
pub fn open_file(path: &str) -> Result<(), String> {
    let p = Path::new(path);
    if !p.starts_with(save_dir()) || media_kind(p).is_none() || !p.exists() {
        return Err("ngoài thư mục của S.ynk".into());
    }
    use windows::Win32::UI::Shell::ShellExecuteW;
    let (op, f) = (wide("open"), wide(path));
    let r = unsafe { ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(f.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if r.0 as isize <= 32 {
        return Err("Windows chưa có app mở được file này".into());
    }
    Ok(())
}

pub fn open_folder() {
    let _ = std::process::Command::new("explorer.exe").arg(save_dir()).spawn();
}

/// Xoá ảnh / video S.ynk tự đặt tên cũ hơn 30 ngày (gọi khi mở app; `prune=0` trong cài đặt thì bỏ qua).
pub fn prune() {
    if setting("prune").map(|v| v == "0").unwrap_or(false) {
        return;
    }
    let limit = Duration::from_secs(30 * 86_400);
    if let Ok(rd) = std::fs::read_dir(save_dir()) {
        for e in rd.flatten() {
            let old = e.metadata().ok().and_then(|m| m.modified().ok()).and_then(|t| SystemTime::now().duration_since(t).ok()).map(|a| a > limit).unwrap_or(false);
            if old && media_kind(&e.path()).is_some() && e.file_name().to_string_lossy().starts_with("S.ynk_") {
                let _ = std::fs::remove_file(e.path());
            }
        }
    }
}

/// Đặt chữ vào clipboard (CF_UNICODETEXT).
pub fn set_text(t: &str) -> Result<(), String> {
    unsafe {
        let mut opened = false;
        for _ in 0..10 {
            if OpenClipboard(None).is_ok() {
                opened = true;
                break;
            }
            std::thread::sleep(Duration::from_millis(30));
        }
        if !opened {
            return Err("Clipboard đang bị app khác giữ".into());
        }
        let _ = EmptyClipboard();
        let w: Vec<u16> = t.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes = std::slice::from_raw_parts(w.as_ptr() as *const u8, w.len() * 2);
        put(13, bytes); // CF_UNICODETEXT
        let _ = CloseClipboard();
    }
    Ok(())
}
