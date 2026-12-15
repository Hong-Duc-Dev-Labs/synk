//! Tiện ích chung (lấy từ probe): chuỗi UTF-16, mở ổ, gọi DeviceIoControl, đọc số từ bộ đệm.

use std::ffi::c_void;
use windows::core::{Result, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, HANDLE};
use windows::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING,
};
use windows::Win32::System::IO::DeviceIoControl;

pub fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn from_wide(b: &[u16]) -> String {
    let n = b.iter().position(|&c| c == 0).unwrap_or(b.len());
    String::from_utf16_lossy(&b[..n])
}

/// HANDLE tự đóng khi ra khỏi phạm vi.
pub struct Handle(pub HANDLE);
impl Drop for Handle {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

/// Mở `\\.\X:` với quyền `access` (0 = chỉ hỏi thông tin, không giữ quyền đọc/ghi).
pub fn open_volume(letter: char, access: u32) -> Result<Handle> {
    let w = wide(&format!(r"\\.\{}:", letter));
    unsafe {
        CreateFileW(
            PCWSTR(w.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .map(Handle)
    }
}

/// Mở đường dẫn thiết bị bất kỳ (vd `\\?\usbstor#disk...`).
pub fn open_path(path: &str, access: u32) -> Result<Handle> {
    let w = wide(path);
    unsafe {
        CreateFileW(
            PCWSTR(w.as_ptr()),
            access,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            None,
            OPEN_EXISTING,
            FILE_FLAGS_AND_ATTRIBUTES(0),
            None,
        )
        .map(Handle)
    }
}

pub fn err_text(e: &windows::core::Error) -> String {
    let code = e.code().0 as u32;
    let msg = e.message().trim().to_string();
    if code & 0xFFFF0000 == 0x80070000 {
        format!("lỗi Win32 {} — {}", code & 0xFFFF, msg)
    } else {
        format!("0x{:08X} — {}", code, msg)
    }
}

pub fn ioctl(h: &Handle, code: u32, input: &[u8], out: &mut [u8]) -> Result<usize> {
    let mut ret = 0u32;
    unsafe {
        DeviceIoControl(
            h.0,
            code,
            if input.is_empty() { None } else { Some(input.as_ptr() as *const c_void) },
            input.len() as u32,
            if out.is_empty() { None } else { Some(out.as_mut_ptr() as *mut c_void) },
            out.len() as u32,
            Some(&mut ret),
            None,
        )?;
    }
    Ok(ret as usize)
}

pub fn u16_at(b: &[u8], o: usize) -> u16 {
    u16::from_le_bytes(b[o..o + 2].try_into().unwrap())
}
pub fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes(b[o..o + 4].try_into().unwrap())
}
pub fn u64_at(b: &[u8], o: usize) -> u64 {
    u64::from_le_bytes(b[o..o + 8].try_into().unwrap())
}

/// Chuỗi ASCII kết thúc bằng 0 tại offset (dùng cho STORAGE_DEVICE_DESCRIPTOR).
pub fn cstr_at(b: &[u8], off: usize) -> String {
    if off == 0 || off >= b.len() {
        return String::new();
    }
    let end = b[off..].iter().position(|&c| c == 0).map(|p| off + p).unwrap_or(b.len());
    String::from_utf8_lossy(&b[off..end]).trim().to_string()
}

/// STORAGE_PROPERTY_QUERY { PropertyId, QueryType = PropertyStandardQuery, AdditionalParameters }
pub fn prop_query(prop: i32) -> [u8; 12] {
    let mut q = [0u8; 12];
    q[0..4].copy_from_slice(&prop.to_le_bytes());
    q
}

/// chuỗi trong thông tin phiên bản của exe: "FileDescription", "CompanyName"…
pub fn ver_str(exe: &std::path::Path, key: &str) -> Option<String> {
    use windows::Win32::Storage::FileSystem::{GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW};
    let w = wide(&exe.to_string_lossy());
    unsafe {
        let n = GetFileVersionInfoSizeW(PCWSTR(w.as_ptr()), None);
        if n == 0 {
            return None;
        }
        let mut buf = vec![0u8; n as usize];
        GetFileVersionInfoW(PCWSTR(w.as_ptr()), None, n, buf.as_mut_ptr() as _).ok()?;
        let mut p: *mut c_void = std::ptr::null_mut();
        let mut len = 0u32;
        let tr = wide(r"\VarFileInfo\Translation");
        if !VerQueryValueW(buf.as_ptr() as _, PCWSTR(tr.as_ptr()), &mut p, &mut len).as_bool() || len < 4 {
            return None;
        }
        let lang = *(p as *const u16);
        let cp = *(p as *const u16).add(1);
        let k = wide(&format!(r"\StringFileInfo\{:04x}{:04x}\{}", lang, cp, key));
        if !VerQueryValueW(buf.as_ptr() as _, PCWSTR(k.as_ptr()), &mut p, &mut len).as_bool() || len == 0 {
            return None;
        }
        let s = from_wide(std::slice::from_raw_parts(p as *const u16, len as usize)).trim().to_string();
        (!s.is_empty()).then_some(s)
    }
}

/// 0.9.1 (GĐ 1): thay `tauri::async_runtime::spawn_blocking(f).await` trong lõi — chạy luôn trên luồng hiện tại.
/// Trả `Result` để các đuôi cũ `.unwrap_or_default()` / `.map_err(..)` vẫn dùng được; vỏ giao diện tự đưa lệnh ra luồng nền.
pub fn now<T>(f: impl FnOnce() -> T) -> std::result::Result<T, String> {
    Ok(f())
}
