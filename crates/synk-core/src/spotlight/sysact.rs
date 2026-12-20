//! Thực thi hành động hệ thống bằng Win32 cho Spotlight (không UI).
//! Khoá máy, ngủ, đăng xuất, khởi động lại, tắt máy, dọn thùng rác, tắt/bật tiếng, tắt màn hình.

use windows::core::PCWSTR;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};

/// Chạy hành động theo id; trả lỗi mô tả tiếng Việt để vỏ hiển thị thông báo.
pub fn run(id: &str) -> Result<(), String> {
    match id {
        "lock" => lock_workstation(),
        "sleep" => sleep(),
        "logoff" => exit_windows(ExitKind::Logoff),
        "restart" => exit_windows(ExitKind::Restart),
        "shutdown" => exit_windows(ExitKind::Shutdown),
        "recycle" => empty_recycle_bin(),
        "mute" => mute_toggle(),
        "screen-off" => monitor_off(),
        other => Err(format!("Hành động hệ thống chưa hỗ trợ: {other}")),
    }
}

pub fn lock_workstation() -> Result<(), String> {
    use windows::Win32::System::Shutdown::LockWorkStation;
    unsafe { LockWorkStation().map_err(|e| format!("Không khoá được máy: {e}")) }
}

pub fn sleep() -> Result<(), String> {
    use windows::Win32::System::Power::SetSuspendState;
    // ngủ (không hibernation), không ép buộc, không tắt sự kiện đánh thức
    if unsafe { SetSuspendState(false, false, false) } {
        Ok(())
    } else {
        Err("Không đưa máy vào chế độ ngủ được".into())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExitKind {
    Logoff,
    Restart,
    Shutdown,
}

fn enable_shutdown_privilege() {
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, HANDLE, LUID};
    use windows::Win32::Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut tok = HANDLE::default();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut tok).is_err() {
            return;
        }
        let mut luid = LUID::default();
        if LookupPrivilegeValueW(PCWSTR::null(), w!("SeShutdownPrivilege"), &mut luid).is_ok() {
            let tp = TOKEN_PRIVILEGES {
                PrivilegeCount: 1,
                Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }],
            };
            let _ = AdjustTokenPrivileges(tok, false, Some(&tp), 0, None, None);
        }
        let _ = CloseHandle(tok);
    }
}

pub fn exit_windows(kind: ExitKind) -> Result<(), String> {
    use windows::Win32::System::Shutdown::{ExitWindowsEx, EWX_LOGOFF, EWX_REBOOT, EWX_SHUTDOWN, SHUTDOWN_REASON};
    enable_shutdown_privilege();
    let (flag, what) = match kind {
        ExitKind::Logoff => (EWX_LOGOFF, "đăng xuất"),
        ExitKind::Restart => (EWX_REBOOT, "khởi động lại"),
        ExitKind::Shutdown => (EWX_SHUTDOWN, "tắt máy"),
    };
    unsafe { ExitWindowsEx(flag, SHUTDOWN_REASON(0)).map_err(|e| format!("Không {what} được: {e}")) }
}

pub fn empty_recycle_bin() -> Result<(), String> {
    use windows::Win32::UI::Shell::SHEmptyRecycleBinW;
    // SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND
    let flags = 0x1 | 0x2 | 0x4;
    unsafe { SHEmptyRecycleBinW(None, PCWSTR::null(), flags).map_err(|e| format!("Không dọn được thùng rác: {e}")) }
}

pub fn mute_toggle() -> Result<(), String> {
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYBD_EVENT_FLAGS, VK_VOLUME_MUTE};
    unsafe {
        keybd_event(VK_VOLUME_MUTE.0 as u8, 0, KEYBD_EVENT_FLAGS(0), 0);
        keybd_event(VK_VOLUME_MUTE.0 as u8, 0, KEYBD_EVENT_FLAGS(2), 0); // KEYEVENTF_KEYUP
    }
    Ok(())
}

pub fn monitor_off() -> Result<(), String> {
    use windows::Win32::UI::WindowsAndMessaging::{SendMessageW, HWND_BROADCAST, SC_MONITORPOWER, WM_SYSCOMMAND};
    unsafe {
        // SC_MONITORPOWER = 2 → tắt màn hình (chuẩn Windows)
        SendMessageW(HWND_BROADCAST, WM_SYSCOMMAND, Some(WPARAM(SC_MONITORPOWER as usize)), Some(LPARAM(2)));
    }
    Ok(())
}

/// Kiểm tra id có phải hành động hệ thống Spotlight hỗ trợ không.
pub fn supports(id: &str) -> bool {
    matches!(id, "lock" | "sleep" | "logoff" | "restart" | "shutdown" | "recycle" | "mute" | "screen-off")
}

/// Không dùng trong unit test: chỉ để tham chiếu kiểu HWND khi biên dịch.
#[allow(dead_code)]
fn _type_hint(_h: HWND) {}
