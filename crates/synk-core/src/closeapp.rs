//! Đóng app đang giữ ổ.
//! - Lịch sự: gửi WM_CLOSE tới cửa sổ chính của app (như bấm ✕ — app tự hỏi lưu file).
//! - Explorer: chỉ đóng các cửa sổ thư mục đang mở ổ (qua Shell.Application), không đụng taskbar / desktop.
//! - App dòng lệnh / chạy nền không có cửa sổ: gửi Ctrl+C vào console của nó; không có console = helper → tắt thẳng.
//! - Buộc tắt: TerminateProcess (mất phần chưa lưu) — giao diện phải hỏi xác nhận trước.

use std::ffi::c_void;
use std::sync::Mutex;

use windows::core::{Interface, BOOL};
use windows::Win32::Foundation::{CloseHandle, HWND, LPARAM, WPARAM};
use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, CLSCTX_ALL, COINIT_APARTMENTTHREADED};
use windows::Win32::System::Console::{AttachConsole, FreeConsole, GenerateConsoleCtrlEvent, SetConsoleCtrlHandler, CTRL_C_EVENT};
use windows::Win32::System::Threading::{OpenProcess, TerminateProcess, PROCESS_TERMINATE};
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Shell::{IShellWindows, IWebBrowser2, ShellWindows};
use windows::Win32::UI::WindowsAndMessaging::{EnumWindows, GetWindow, GetWindowThreadProcessId, IsWindow, IsWindowVisible, PostMessageW, GW_OWNER, WM_CLOSE};

/// Giải mã %xx trong URL file:///.
fn url_path(url: &str) -> String {
    let s = url.strip_prefix("file:///").unwrap_or(url);
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            if let Ok(v) = u8::from_str_radix(&s[i + 1..i + 3], 16) {
                out.push(v);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).replace('/', "\\")
}

/// Đóng cửa sổ Explorer đang mở thư mục trên ổ. Trả về số cửa sổ đã đóng.
pub fn close_explorer_windows(letter: char) -> Result<usize, String> {
    let want = format!("{}:", letter.to_ascii_uppercase());
    // COM cần luồng riêng (STA)
    std::thread::spawn(move || unsafe {
        let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> windows::core::Result<usize> {
            let sw: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
            let n = sw.Count()?;
            let mut targets = Vec::new();
            for i in 0..n {
                let Ok(disp) = sw.Item(&VARIANT::from(i)) else { continue };
                let Ok(wb) = disp.cast::<IWebBrowser2>() else { continue };
                let url = wb.LocationURL().map(|b| b.to_string()).unwrap_or_default();
                if url_path(&url).to_ascii_uppercase().starts_with(&want) {
                    targets.push(wb);
                }
            }
            let c = targets.len();
            for wb in targets {
                let _ = wb.Quit();
            }
            Ok(c)
        })();
        CoUninitialize();
        r.map_err(|e| e.message().to_string())
    })
    .join()
    .map_err(|_| "lỗi luồng COM".to_string())?
}

struct Find {
    /// None = lấy cửa sổ của mọi tiến trình
    pids: Option<Vec<u32>>,
    hwnds: Vec<(u32, isize)>,
}

unsafe extern "system" fn each(h: HWND, l: LPARAM) -> BOOL {
    let f = &mut *(l.0 as *mut Find);
    let mut pid = 0u32;
    GetWindowThreadProcessId(h, Some(&mut pid));
    let want = f.pids.as_ref().is_none_or(|p| p.contains(&pid));
    if want && IsWindowVisible(h).as_bool() && GetWindow(h, GW_OWNER).map(|o| o.is_invalid()).unwrap_or(true) {
        f.hwnds.push((pid, h.0 as isize));
    }
    BOOL(1)
}

fn enum_windows(pids: Option<Vec<u32>>) -> Vec<(u32, isize)> {
    let mut f = Find { pids, hwnds: vec![] };
    unsafe {
        let _ = EnumWindows(Some(each), LPARAM(&mut f as *mut Find as isize));
    }
    f.hwnds
}

/// PID của mọi tiến trình đang có cửa sổ chính hiện (1 lần EnumWindows — dùng khi quét).
pub fn pids_with_window() -> std::collections::HashSet<u32> {
    enum_windows(None).into_iter().map(|(p, _)| p).collect()
}

/// Gửi WM_CLOSE tới các cửa sổ chính (hiện, không có chủ) của nhóm tiến trình. Trả về các cửa sổ đã gửi.
pub fn close_windows(pids: &[u32]) -> Vec<isize> {
    let hw: Vec<isize> = enum_windows(Some(pids.to_vec())).into_iter().map(|(_, h)| h).collect();
    unsafe {
        for h in &hw {
            let _ = PostMessageW(Some(HWND(*h as *mut c_void)), WM_CLOSE, WPARAM(0), LPARAM(0));
        }
    }
    hw
}

/// Sau WM_CLOSE: cửa sổ vẫn còn nhưng đã ẩn = app thu xuống khay (Claude, Discord, Teams…) chứ không thoát.
pub fn hidden_to_tray(hwnds: &[isize]) -> bool {
    !hwnds.is_empty()
        && hwnds.iter().all(|h| unsafe {
            let h = HWND(*h as *mut c_void);
            IsWindow(Some(h)).as_bool() && !IsWindowVisible(h).as_bool()
        })
}

static CONSOLE: Mutex<()> = Mutex::new(());

/// App dòng lệnh (Claude Code, node, esbuild…): gắn tạm vào console của nó và gửi Ctrl+C 2 lần
/// (như bấm Ctrl+C trong cửa sổ dòng lệnh; Claude Code cần 2 lần). false = tiến trình không có console.
pub fn console_ctrl_c(pid: u32) -> bool {
    let _g = CONSOLE.lock().unwrap_or_else(|e| e.into_inner());
    unsafe {
        let _ = FreeConsole();
        if AttachConsole(pid).is_err() {
            return false;
        }
        // chính S.ynk cũng đang gắn vào console đó — bỏ qua Ctrl+C cho mình
        let _ = SetConsoleCtrlHandler(None, true);
        let ok = GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0).is_ok();
        std::thread::sleep(std::time::Duration::from_millis(450));
        let _ = GenerateConsoleCtrlEvent(CTRL_C_EVENT, 0);
        std::thread::sleep(std::time::Duration::from_millis(250));
        let _ = FreeConsole();
        let _ = SetConsoleCtrlHandler(None, false);
        ok
    }
}

/// Không bao giờ buộc tắt (tắt là mất taskbar / làm treo Windows).
pub fn protected(exe: &str) -> bool {
    matches!(
        exe.to_ascii_lowercase().as_str(),
        "explorer.exe" | "system" | "csrss.exe" | "wininit.exe" | "winlogon.exe" | "services.exe" | "lsass.exe" | "smss.exe"
            | "svchost.exe" | "dwm.exe" | "fontdrvhost.exe" | "sihost.exe" | "searchindexer.exe" | "searchhost.exe"
            | "startmenuexperiencehost.exe" | "shellexperiencehost.exe" | "textinputhost.exe" | "ctfmon.exe"
    )
}

/// Buộc tắt cả nhóm tiến trình (gốc + tiến trình con cùng app). Lỗi chỉ trả về khi không tắt được cái nào.
pub fn kill_all(pids: &[u32]) -> Result<(), String> {
    let mut last = None;
    let mut any = false;
    for &p in pids {
        match kill(p) {
            Ok(()) => any = true,
            Err(e) => last = Some(e),
        }
    }
    if any { Ok(()) } else { Err(last.unwrap_or_else(|| "không có tiến trình".into())) }
}

/// Restart Manager: nhờ Windows đóng app như khi cài cập nhật (app tự lưu / ghi bản khôi phục, như Office, Adobe).
/// Cờ RmShutdownOnlyRegistered: chỉ đóng khi MỌI tiến trình trong nhóm đã đăng ký khởi động lại với Windows,
/// không thì Windows không đụng gì → trả Err để dùng cách WM_CLOSE. Gọi chặn (có thể lâu khi app hỏi lưu).
pub fn rm_shutdown(pids: &[u32]) -> Result<(), String> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::RestartManager::*;
    use windows::Win32::System::Threading::{GetProcessTimes, PROCESS_QUERY_LIMITED_INFORMATION};
    let procs: Vec<RM_UNIQUE_PROCESS> = pids
        .iter()
        .filter_map(|&pid| unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let (mut c, mut e, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
            let r = GetProcessTimes(h, &mut c, &mut e, &mut k, &mut u);
            let _ = CloseHandle(h);
            r.ok().map(|_| RM_UNIQUE_PROCESS { dwProcessId: pid, ProcessStartTime: c })
        })
        .collect();
    if procs.is_empty() {
        return Err("không mở được tiến trình".into());
    }
    unsafe {
        let mut sess = 0u32;
        let mut key = [0u16; CCH_RM_SESSION_KEY as usize + 1];
        let r = RmStartSession(&mut sess, None, PWSTR(key.as_mut_ptr()));
        if r.0 != 0 {
            return Err(format!("RmStartSession lỗi {}", r.0));
        }
        let mut res = RmRegisterResources(sess, None, Some(&procs), None);
        if res.0 == 0 {
            res = RmShutdown(sess, RmShutdownOnlyRegistered.0 as u32, None);
        }
        let _ = RmEndSession(sess);
        if res.0 == 0 { Ok(()) } else { Err(format!("Restart Manager không đóng được (mã {})", res.0)) }
    }
}

/// Đưa cửa sổ của nhóm tiến trình lên trước (bỏ thu nhỏ nếu cần). false = app không có cửa sổ.
pub fn focus(pids: &[u32]) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, SetForegroundWindow, ShowWindow, SW_RESTORE};
    let hw = enum_windows(Some(pids.to_vec()));
    let Some(&(_, h)) = hw.first() else { return false };
    let h = HWND(h as *mut c_void);
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        }
        let _ = SetForegroundWindow(h);
    }
    true
}

pub fn kill(pid: u32) -> Result<(), String> {
    unsafe {
        let h = OpenProcess(PROCESS_TERMINATE, false, pid).map_err(|e| format!("không mở được tiến trình: {}", e.message()))?;
        let r = TerminateProcess(h, 1);
        let _ = CloseHandle(h);
        r.map_err(|e| format!("Windows không cho tắt: {}", e.message()))
    }
}
