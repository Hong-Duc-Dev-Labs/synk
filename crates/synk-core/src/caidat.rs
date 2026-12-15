//! 0.7.3 — Trang Cài đặt chung: tự chạy cùng Windows, thư mục lưu ảnh / video, tự xoá 30 ngày, mở thư mục log.
//! Cài đặt nằm chung file `%LOCALAPPDATA%\S.ynk\chup.txt` (khoá=giá trị) với phần chụp.

use serde::Serialize;
use std::path::PathBuf;
use windows::core::{HSTRING, PCWSTR};
use windows::Win32::Foundation::{ERROR_SUCCESS, HWND};
use windows::Win32::System::Registry::*;

use crate::settings::{save_dir, set_setting, setting};
use crate::util::wide;

const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
const APPROVED: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run";
const NAME: &str = "S.ynk";

#[derive(Serialize)]
pub struct SetOut {
    /// có mục Run của S.ynk và không bị tắt trong Task Manager
    pub autostart: bool,
    pub save_dir: String,
    /// đang dùng thư mục mặc định Pictures\S.ynk
    pub default_dir: bool,
    /// tự xoá ảnh / video của S.ynk cũ hơn 30 ngày
    pub prune: bool,
    /// thư mục chứa S.ynk.exe đang chạy
    pub exe_dir: String,
    pub log_dir: String,
}

fn log_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("S.ynk")
}

fn reg_get(path: &str, name: &str) -> Option<Vec<u8>> {
    let (k, v) = (wide(path), wide(name));
    let mut n = 0u32;
    unsafe {
        if RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_ANY, None, None, Some(&mut n)) != ERROR_SUCCESS {
            return None;
        }
        let mut buf = vec![0u8; n as usize];
        (RegGetValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_ANY, None, Some(buf.as_mut_ptr() as _), Some(&mut n)) == ERROR_SUCCESS).then(|| {
            buf.truncate(n as usize);
            buf
        })
    }
}

fn autostart_on() -> bool {
    // Task Manager tắt = byte đầu của StartupApproved là số lẻ
    reg_get(RUN, NAME).is_some() && reg_get(APPROVED, NAME).and_then(|b| b.first().copied()).map(|b| b % 2 == 0).unwrap_or(true)
}

fn out() -> SetOut {
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.display().to_string())).unwrap_or_default();
    SetOut {
        autostart: autostart_on(),
        save_dir: save_dir().display().to_string(),
        default_dir: setting("savedir").filter(|s| !s.is_empty()).is_none(),
        prune: setting("prune").map(|v| v != "0").unwrap_or(true),
        exe_dir,
        log_dir: log_dir().display().to_string(),
    }
}

pub fn set_get() -> SetOut {
    out()
}

/// bật: ghi mục Run (chạy ẩn dưới khay) + gỡ cờ "tắt" của Task Manager. Tắt: xoá mục Run.
pub fn set_autostart(on: bool) -> Result<SetOut, String> {
    let (run, name) = (wide(RUN), wide(NAME));
    unsafe {
        if on {
            let exe = std::env::current_exe().map_err(|e| e.to_string())?;
            let cmd: Vec<u16> = format!("\"{}\" --tray", exe.display()).encode_utf16().chain(std::iter::once(0)).collect();
            let bytes = std::slice::from_raw_parts(cmd.as_ptr() as *const u8, cmd.len() * 2);
            let r = RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(run.as_ptr()), PCWSTR(name.as_ptr()), REG_SZ.0, Some(bytes.as_ptr() as _), bytes.len() as u32);
            if r != ERROR_SUCCESS {
                return Err(format!("Windows không cho ghi mục khởi động (mã {})", r.0));
            }
            let ap = wide(APPROVED);
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(ap.as_ptr()), PCWSTR(name.as_ptr()));
        } else {
            let _ = RegDeleteKeyValueW(HKEY_CURRENT_USER, PCWSTR(run.as_ptr()), PCWSTR(name.as_ptr()));
        }
    }
    Ok(out())
}

pub fn set_prune(on: bool) -> SetOut {
    set_setting("prune", if on { "1" } else { "0" });
    out()
}

/// hộp chọn thư mục của Windows (IFileOpenDialog, chế độ chọn thư mục) — chạy trên luồng STA riêng
pub fn set_pick_dir() -> Result<SetOut, String> {
    let owner = crate::sink::owner();
    let start = save_dir();
    let picked = std::thread::spawn(move || pick_folder(owner, &start, "Chọn thư mục lưu ảnh / video của S.ynk")).join().map_err(|_| "lỗi hộp chọn thư mục".to_string())??;
    let Some(dir) = picked else { return Ok(out()) }; // bấm Huỷ
    std::fs::create_dir_all(&dir).map_err(|e| format!("không tạo được thư mục: {e}"))?;
    // thử ghi 1 file để chắc có quyền
    let probe = dir.join(".synk-thu-ghi");
    std::fs::write(&probe, b"ok").map_err(|_| "Không ghi được vào thư mục này (thiếu quyền) — chọn thư mục khác".to_string())?;
    let _ = std::fs::remove_file(probe);
    set_setting("savedir", &dir.display().to_string());
    crate::settings::reset_save_dir();
    crate::sink::emit(crate::sink::Event::CapHistory);
    Ok(out())
}

pub fn set_reset_dir() -> SetOut {
    set_setting("savedir", "");
    crate::settings::reset_save_dir();
    crate::sink::emit(crate::sink::Event::CapHistory);
    out()
}

/// mở thư mục trong Explorer: "save" | "log" | "exe"
pub fn set_open(which: String) {
    let o = out();
    let d = match which.as_str() {
        "log" => o.log_dir,
        "exe" => o.exe_dir,
        _ => o.save_dir,
    };
    let _ = std::process::Command::new("explorer.exe").arg(d).spawn();
}

pub fn pick_folder(owner: isize, start: &std::path::Path, title: &str) -> Result<Option<PathBuf>, String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    let e = |e: windows::core::Error| e.message().to_string();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        d.SetOptions(d.GetOptions().map_err(e)? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM | FOS_PATHMUSTEXIST).map_err(e)?;
        d.SetTitle(&HSTRING::from(title)).map_err(e)?;
        if let Ok(it) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(start.display().to_string()), None) {
            let _ = d.SetFolder(&it);
        }
        if d.Show(Some(HWND(owner as _))).is_err() {
            return Ok(None); // huỷ
        }
        let it = d.GetResult().map_err(e)?;
        let p = it.GetDisplayName(SIGDN_FILESYSPATH).map_err(e)?;
        let s = p.to_string().map_err(|_| "đường dẫn lạ".to_string())?;
        CoTaskMemFree(Some(p.0 as _));
        Ok(Some(PathBuf::from(s)))
    }
}

/// Hộp chọn nhiều file của Windows (IFileOpenDialog) — chạy trên luồng STA riêng.
pub fn pick_files(owner: isize, start: &std::path::Path, title: &str) -> Result<Vec<PathBuf>, String> {
    use windows::Win32::System::Com::*;
    use windows::Win32::UI::Shell::*;
    let e = |e: windows::core::Error| e.message().to_string();
    unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        d.SetOptions(d.GetOptions().map_err(e)? | FOS_ALLOWMULTISELECT | FOS_FORCEFILESYSTEM | FOS_FILEMUSTEXIST | FOS_PATHMUSTEXIST).map_err(e)?;
        d.SetTitle(&HSTRING::from(title)).map_err(e)?;
        if let Ok(it) = SHCreateItemFromParsingName::<_, _, IShellItem>(&HSTRING::from(start.display().to_string()), None) {
            let _ = d.SetFolder(&it);
        }
        if d.Show(Some(HWND(owner as _))).is_err() {
            return Ok(Vec::new());
        }
        let arr = d.GetResults().map_err(e)?;
        let n = arr.GetCount().map_err(e)?;
        let mut out = Vec::new();
        for i in 0..n {
            let it = arr.GetItemAt(i).map_err(e)?;
            let p = it.GetDisplayName(SIGDN_FILESYSPATH).map_err(e)?;
            let s = p.to_string().map_err(|_| "đường dẫn lạ".to_string())?;
            CoTaskMemFree(Some(p.0 as _));
            out.push(PathBuf::from(s));
        }
        Ok(out)
    }
}
