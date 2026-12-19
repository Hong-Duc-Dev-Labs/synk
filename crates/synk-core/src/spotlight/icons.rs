//! Icon ứng dụng thật của Windows cho Spotlight:
//! - Trích icon 48×48 (PNG RGBA) bằng `IShellItemImageFactory` (hỗ trợ cả `.lnk`, `.exe` và
//!   `shell:AppsFolder\…` / MSIX), dự phòng `SHGetFileInfoW` cho đường dẫn tệp.
//! - Cache theo khoá băm của payload ở `%LOCALAPPDATA%\S.ynk\spot-icons\`, giới hạn số lượng.
//! - Hàm thuần (khoá, đường dẫn cache, mã hoá/giải mã PNG, chuyển BGRA→RGBA) có unit test;
//!   phần gọi Win32 chạy ở luồng nền và bỏ qua lỗi để giao diện tự lùi về badge chữ cái.

use std::path::{Path, PathBuf};

use crate::settings;

/// Kích thước nguồn trích (px) — đủ nét cho badge 20 px ở màn 200%.
pub const ICON_SIZE: u32 = 48;
/// Tăng khi đổi định dạng / cách trích để cache cũ không bị dùng nhầm.
pub const ICON_CACHE_VERSION: &str = "v1";
/// Giới hạn số icon giữ trong thư mục cache.
pub const ICON_CACHE_MAX: usize = 400;
/// Kích thước tối đa chấp nhận khi giải mã PNG icon (chặn file cache hỏng khai báo ảnh khổng lồ).
pub const ICON_MAX_DIM: u32 = 512;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IconTarget {
    /// `shell:AppsFolder\…` hoặc shell namespace khác
    ShellApps,
    /// Đường dẫn tệp / lối tắt trên đĩa
    File,
    /// URI (`steam://`, `https://`…) hoặc chuỗi rỗng — không trích icon
    None,
}

fn has_uri_scheme(s: &str) -> bool {
    let s = s.trim();
    let Some((scheme, _)) = s.split_once("://") else { return false };
    !scheme.is_empty() && scheme.chars().all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

pub fn classify_target(target: &str) -> IconTarget {
    let t = target.trim();
    if t.is_empty() {
        return IconTarget::None;
    }
    if t.get(..6).is_some_and(|p| p.eq_ignore_ascii_case("shell:")) {
        return IconTarget::ShellApps;
    }
    if has_uri_scheme(t) {
        return IconTarget::None;
    }
    IconTarget::File
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        h ^= b as u64;
        h = h.wrapping_mul(0x0000_0100_0000_01b3);
    }
    h
}

/// Khoá cache ổn định cho payload (không phân biệt hoa thường, bỏ khoảng trắng đầu cuối).
pub fn icon_key(target: &str) -> String {
    let norm = target.trim().to_lowercase();
    format!("{ICON_CACHE_VERSION}-{:016x}", fnv1a64(norm.as_bytes()))
}

/// Đường dẫn file PNG trong thư mục cache cho trước (hàm thuần để test).
pub fn icon_cache_path_in(dir: &Path, target: &str) -> PathBuf {
    dir.join(format!("{}.png", icon_key(target)))
}

pub fn icon_cache_dir() -> PathBuf {
    settings::settings_file().with_file_name("spot-icons")
}

pub fn icon_cache_path(target: &str) -> PathBuf {
    icon_cache_path_in(&icon_cache_dir(), target)
}

pub fn is_png(bytes: &[u8]) -> bool {
    bytes.len() >= 8 && bytes[..8] == [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a]
}

/// Mã hoá RGBA8 (straight alpha) thành PNG.
pub fn encode_png_rgba(width: u32, height: u32, rgba: &[u8]) -> Result<Vec<u8>, String> {
    let need = width as usize * height as usize * 4;
    if width == 0 || height == 0 || rgba.len() != need {
        return Err("Kích thước ảnh không khớp".into());
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, width, height);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        let mut w = enc.write_header().map_err(|e| e.to_string())?;
        w.write_image_data(rgba).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Giải mã PNG RGBA8 (dùng cho test định dạng và kiểm tra cache hỏng).
pub fn decode_png_rgba(bytes: &[u8]) -> Result<(u32, u32, Vec<u8>), String> {
    if !is_png(bytes) {
        return Err("Không phải PNG".into());
    }
    let dec = png::Decoder::new(std::io::Cursor::new(bytes));
    let mut reader = dec.read_info().map_err(|e| e.to_string())?;
    let info = reader.info().clone();
    if info.color_type != png::ColorType::Rgba || info.bit_depth != png::BitDepth::Eight {
        return Err("Chỉ nhận PNG RGBA 8-bit".into());
    }
    let (w, h) = (info.width, info.height);
    if w == 0 || h == 0 || w > ICON_MAX_DIM || h > ICON_MAX_DIM {
        return Err("Kích thước ảnh không hợp lệ".into());
    }
    let mut buf = vec![0u8; reader.output_buffer_size().ok_or("PNG quá lớn")?];
    let frame = reader.next_frame(&mut buf).map_err(|e| e.to_string())?;
    buf.truncate(frame.buffer_size());
    if buf.len() != w as usize * h as usize * 4 {
        return Err("PNG thiếu dữ liệu".into());
    }
    Ok((w, h, buf))
}

/// BGRA (alpha nhân trước) → RGBA (alpha thẳng) để ghi PNG; bỏ alpha nhân trước đúng chuẩn.
pub fn bgra_premul_to_rgba(src: &[u8]) -> Vec<u8> {
    let mut out = vec![0u8; src.len()];
    for (s, d) in src.chunks_exact(4).zip(out.chunks_exact_mut(4)) {
        let (b, g, r, a) = (s[0], s[1], s[2], s[3]);
        if a == 0 {
            continue;
        }
        let un = |c: u8| -> u8 {
            if a == 255 {
                c
            } else {
                ((c as u32 * 255 + a as u32 / 2) / a as u32).min(255) as u8
            }
        };
        d[0] = un(r);
        d[1] = un(g);
        d[2] = un(b);
        d[3] = a;
    }
    out
}

/// Xoá bớt icon cũ nhất trong thư mục cache để giữ số lượng ≤ `max`.
pub fn prune_cache_dir(dir: &Path, max: usize) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    let mut files: Vec<(std::time::SystemTime, PathBuf)> = Vec::new();
    for e in rd.flatten() {
        let p = e.path();
        if p.extension().and_then(|s| s.to_str()).is_some_and(|s| s.eq_ignore_ascii_case("png")) {
            if let Ok(m) = e.metadata() {
                files.push((m.modified().unwrap_or(std::time::UNIX_EPOCH), p));
            }
        }
    }
    if files.len() <= max {
        return;
    }
    files.sort_by(|a, b| a.0.cmp(&b.0));
    let extra = files.len() - max;
    for (_, p) in files.into_iter().take(extra) {
        let _ = std::fs::remove_file(p);
    }
}

/// Cache chỉ hợp lệ khi giải mã được đầy đủ, đúng RGBA 8-bit và kích thước nằm trong giới hạn.
/// Chữ ký `is_png` một mình không đủ: file hỏng/thiếu byte từng bị dùng mãi và UI gắn icon_miss.
pub fn valid_icon_png(bytes: &[u8]) -> bool {
    decode_png_rgba(bytes).is_ok()
}

fn read_valid_cache(path: &Path) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    valid_icon_png(&bytes).then_some(bytes)
}

fn write_cache_png(dir: &Path, path: &Path, png: &[u8]) -> bool {
    let _ = std::fs::create_dir_all(dir);
    let tmp = path.with_extension("png.tmp");
    if std::fs::write(&tmp, png).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(&tmp);
        return false;
    }
    true
}

/// Đọc cache hợp lệ; nếu thiếu/hỏng thì gọi `extract`, xác thực PNG mới rồi ghi đè cache.
fn icon_cache_or_extract(path: &Path, dir: &Path, extract: impl FnOnce() -> Option<Vec<u8>>) -> Option<Vec<u8>> {
    if let Some(bytes) = read_valid_cache(path) {
        return Some(bytes);
    }
    let png = extract()?;
    if !valid_icon_png(&png) {
        return None;
    }
    let _ = write_cache_png(dir, path, &png);
    Some(png)
}

/// Trả PNG icon đã cache, nếu chưa có hoặc hỏng thì trích từ Windows, ghi cache và trả về.
/// Gọi ở luồng nền; lỗi trả `None` để giao diện dùng badge chữ cái.
pub fn load_or_extract_png(target: &str) -> Option<Vec<u8>> {
    if classify_target(target) == IconTarget::None {
        return None;
    }
    let dir = icon_cache_dir();
    let path = icon_cache_path_in(&dir, target);
    let out = icon_cache_or_extract(&path, &dir, || extract_png(target, ICON_SIZE).ok());
    if out.is_some() {
        prune_cache_dir(&dir, ICON_CACHE_MAX);
    }
    out
}

#[cfg(windows)]
mod win {
    use super::*;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::SIZE;
    use windows::Win32::Graphics::Gdi::{
        BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits, GetObjectW, HDC, HGDIOBJ,
    };
    use windows::Win32::System::Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE};
    use windows::Win32::UI::Shell::{
        SHCreateItemFromParsingName, SHGetFileInfoW, SHFILEINFOW, SHGFI_ICON, SHGFI_LARGEICON, SIIGBF_BIGGERSIZEOK, SIIGBF_ICONONLY,
        IShellItemImageFactory,
    };
    use windows::Win32::UI::WindowsAndMessaging::{DestroyIcon, GetIconInfo, ICONINFO};

    /// HBITMAP 32bpp (BGRA, alpha nhân trước) → RGBA thẳng, kích thước thật của bitmap.
    unsafe fn hbitmap_to_rgba(hbm: windows::Win32::Graphics::Gdi::HBITMAP) -> Result<(u32, u32, Vec<u8>), String> {
        if hbm.0.is_null() {
            return Err("HBITMAP rỗng".into());
        }
        let mut bm = BITMAP::default();
        if GetObjectW(HGDIOBJ(hbm.0), std::mem::size_of::<BITMAP>() as i32, Some(&mut bm as *mut _ as *mut core::ffi::c_void)) == 0 {
            return Err("GetObjectW lỗi".into());
        }
        let (w, h) = (bm.bmWidth, bm.bmHeight);
        if w <= 0 || h <= 0 || w > 512 || h > 512 {
            return Err("Kích thước icon không hợp lệ".into());
        }
        let mut bmi = BITMAPINFO::default();
        bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        bmi.bmiHeader.biWidth = w;
        bmi.bmiHeader.biHeight = -h; // top-down
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        bmi.bmiHeader.biCompression = 0; // BI_RGB
        let mut buf = vec![0u8; w as usize * h as usize * 4];
        let hdc: HDC = GetDC(None);
        let lines = GetDIBits(hdc, hbm, 0, h as u32, Some(buf.as_mut_ptr() as *mut core::ffi::c_void), &mut bmi, DIB_RGB_COLORS);
        let _ = windows::Win32::Graphics::Gdi::ReleaseDC(None, hdc);
        if lines == 0 {
            return Err("GetDIBits lỗi".into());
        }
        // Vài icon cũ không có kênh alpha → coi như đục hoàn toàn.
        if !buf.chunks_exact(4).any(|p| p[3] != 0) {
            for p in buf.chunks_exact_mut(4) {
                p[3] = 255;
            }
        }
        Ok((w as u32, h as u32, bgra_premul_to_rgba(&buf)))
    }

    unsafe fn fallback_file_icon(wide: &[u16]) -> Result<(u32, u32, Vec<u8>), String> {
        use windows::Win32::Storage::FileSystem::FILE_FLAGS_AND_ATTRIBUTES;
        use windows::Win32::UI::WindowsAndMessaging::HICON;
        let mut info = SHFILEINFOW::default();
        let ok = SHGetFileInfoW(
            PCWSTR(wide.as_ptr()),
            FILE_FLAGS_AND_ATTRIBUTES(0),
            Some(&mut info),
            std::mem::size_of::<SHFILEINFOW>() as u32,
            SHGFI_ICON | SHGFI_LARGEICON,
        );
        if ok == 0 || info.hIcon.0.is_null() {
            return Err("SHGetFileInfo lỗi".into());
        }
        let hicon: HICON = info.hIcon;
        let mut ii = ICONINFO::default();
        let res = if GetIconInfo(hicon, &mut ii).is_ok() {
            let r = if !ii.hbmColor.0.is_null() { hbitmap_to_rgba(ii.hbmColor) } else { Err("Icon không có bitmap màu".into()) };
            if !ii.hbmColor.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(ii.hbmColor.0));
            }
            if !ii.hbmMask.0.is_null() {
                let _ = DeleteObject(HGDIOBJ(ii.hbmMask.0));
            }
            r
        } else {
            Err("GetIconInfo lỗi".into())
        };
        let _ = DestroyIcon(hicon);
        res
    }

    pub fn extract(target: &str, size: u32) -> Result<Vec<u8>, String> {
        let wide = crate::util::wide(target.trim());
        let kind = classify_target(target);
        if kind == IconTarget::None {
            return Err("Không hỗ trợ trích icon cho đích này".into());
        }
        unsafe {
            let co = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
            let inited = co.is_ok();
            let res = (|| -> Result<Vec<u8>, String> {
                let try_factory = || -> Result<(u32, u32, Vec<u8>), String> {
                    let factory: IShellItemImageFactory =
                        SHCreateItemFromParsingName(PCWSTR(wide.as_ptr()), None).map_err(|e| e.message())?;
                    let hbm = factory
                        .GetImage(SIZE { cx: size as i32, cy: size as i32 }, SIIGBF_ICONONLY | SIIGBF_BIGGERSIZEOK)
                        .map_err(|e| e.message())?;
                    let r = hbitmap_to_rgba(hbm);
                    let _ = DeleteObject(HGDIOBJ(hbm.0));
                    r
                };
                let decoded = match try_factory() {
                    Ok(v) => v,
                    Err(first) => {
                        if kind == IconTarget::File {
                            fallback_file_icon(&wide).map_err(|_| first)?
                        } else {
                            return Err(first);
                        }
                    }
                };
                encode_png_rgba(decoded.0, decoded.1, &decoded.2)
            })();
            if inited {
                CoUninitialize();
            }
            res
        }
    }
}

/// Trích icon từ Windows (48×48, PNG RGBA).
pub fn extract_png(target: &str, size: u32) -> Result<Vec<u8>, String> {
    #[cfg(windows)]
    {
        win::extract(target, size)
    }
    #[cfg(not(windows))]
    {
        let _ = (target, size);
        Err("Chỉ hỗ trợ Windows".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cache_key_stable_case_insensitive_and_distinct() {
        let a = icon_key(r"C:\Start\Google Chrome.lnk");
        let b = icon_key(r"  c:\start\google chrome.lnk ");
        assert_eq!(a, b);
        assert!(a.starts_with("v1-"));
        assert_eq!(a.len(), 3 + 16);
        assert_ne!(a, icon_key(r"shell:AppsFolder\Chrome"));
        assert_ne!(icon_key("a"), icon_key("b"));
        let dir = Path::new(r"C:\cache\icons");
        assert_eq!(
            icon_cache_path_in(dir, r"C:\Start\Google Chrome.lnk"),
            dir.join(format!("{a}.png"))
        );
    }

    #[test]
    fn target_classification() {
        assert_eq!(classify_target(""), IconTarget::None);
        assert_eq!(classify_target("   "), IconTarget::None);
        assert_eq!(classify_target("https://example.com"), IconTarget::None);
        assert_eq!(classify_target("steam://rungameid/570"), IconTarget::None);
        assert_eq!(classify_target(r"shell:AppsFolder\Claude_x!Claude"), IconTarget::ShellApps);
        assert_eq!(classify_target("SHELL:AppsFolder\\X"), IconTarget::ShellApps);
        assert_eq!(classify_target(r"C:\Windows\System32\notepad.exe"), IconTarget::File);
        assert_eq!(classify_target(r"C:\Start\App.lnk"), IconTarget::File);
    }

    #[test]
    fn premultiplied_bgra_converts_to_straight_rgba() {
        // pixel BGRA = (b=50, g=100, r=200, a=128) premultiplied → straight RGB ~ (255, 199, 100)
        let src = [50u8, 100, 200, 128, 0, 0, 0, 0, 10, 20, 30, 255];
        let out = bgra_premul_to_rgba(&src);
        assert_eq!(out[0], ((200u32 * 255 + 64) / 128).min(255) as u8);
        assert_eq!(out[1], ((100u32 * 255 + 64) / 128).min(255) as u8);
        assert_eq!(out[2], ((50u32 * 255 + 64) / 128).min(255) as u8);
        assert_eq!(out[3], 128);
        assert_eq!(&out[4..8], &[0, 0, 0, 0], "alpha 0 giữ trong suốt");
        assert_eq!(&out[8..12], &[30, 20, 10, 255], "alpha 255 giữ nguyên, đổi BGR→RGB");
    }

    #[test]
    fn png_format_roundtrip() {
        let rgba = vec![
            255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 10, 20, 30, 40,
        ];
        let png = encode_png_rgba(2, 2, &rgba).unwrap();
        assert!(is_png(&png));
        let (w, h, back) = decode_png_rgba(&png).unwrap();
        assert_eq!((w, h), (2, 2));
        assert_eq!(back, rgba);
        assert!(!is_png(b""));
        assert!(!is_png(b"not a png"));
        assert!(decode_png_rgba(b"khong phai png").is_err());
        assert!(encode_png_rgba(2, 2, &[0u8; 3]).is_err());
        assert!(encode_png_rgba(0, 2, &[]).is_err());
    }

    #[test]
    fn valid_cache_rejects_corrupt_header_and_oversized_png() {
        // Header PNG hợp lệ nhưng phần dữ liệu sau là rác: is_png vẫn true nhưng giải mã phải lỗi.
        let mut bad = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        bad.extend_from_slice(b"junk junk junk not a valid png stream");
        assert!(is_png(&bad));
        assert!(decode_png_rgba(&bad).is_err());
        assert!(!valid_icon_png(&bad));
        // PNG hợp lệ nhưng vượt kích thước tối đa cho phép cũng bị từ chối.
        let huge = encode_png_rgba(ICON_MAX_DIM + 1, 1, &vec![0u8; (ICON_MAX_DIM as usize + 1) * 4]).unwrap();
        assert!(is_png(&huge));
        assert!(decode_png_rgba(&huge).is_err());
        assert!(!valid_icon_png(&huge));
    }

    #[test]
    fn corrupt_cache_is_re_extracted_and_overwritten() {
        let dir = std::env::temp_dir().join(format!("synk-icon-corrupt-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = icon_cache_path_in(&dir, r"C:\Demo\app.exe");
        let valid = encode_png_rgba(2, 2, &[255, 0, 0, 255, 0, 255, 0, 128, 0, 0, 255, 0, 10, 20, 30, 40]).unwrap();
        // Cache "trông như PNG" nhưng dữ liệu rác.
        let mut corrupt = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        corrupt.extend_from_slice(b"corrupt data");
        std::fs::write(&path, &corrupt).unwrap();

        let mut calls = 0;
        let got = icon_cache_or_extract(&path, &dir, || {
            calls += 1;
            Some(valid.clone())
        })
        .unwrap();
        assert_eq!(calls, 1, "cache hỏng phải buộc trích lại");
        assert_eq!(got, valid);
        assert_eq!(std::fs::read(&path).unwrap(), valid, "file cache hỏng phải bị ghi đè");

        // Lần sau đọc cache đã sửa, không trích lại nữa.
        let got2 = icon_cache_or_extract(&path, &dir, || {
            calls += 1;
            None
        })
        .unwrap();
        assert_eq!(calls, 1);
        assert_eq!(got2, valid);

        // Trích lại thất bại hoặc trả PNG hỏng → None, không ghi đè cache cũ bằng rác.
        std::fs::write(&path, &corrupt).unwrap();
        assert!(icon_cache_or_extract(&path, &dir, || None).is_none());
        assert!(icon_cache_or_extract(&path, &dir, || Some(b"not png".to_vec())).is_none());
        assert_eq!(std::fs::read(&path).unwrap(), corrupt);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn prune_keeps_bounded_count() {
        let dir = std::env::temp_dir().join(format!("synk-icon-prune-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        for i in 0..8 {
            let p = dir.join(format!("v1-{i:016x}.png"));
            std::fs::write(&p, b"x").unwrap();
        }
        prune_cache_dir(&dir, 5);
        let left = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(left, 5);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
