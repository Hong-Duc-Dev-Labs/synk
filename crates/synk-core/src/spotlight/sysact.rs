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
    // SetSuspendState cũng cần SE_SHUTDOWN_NAME như ExitWindowsEx
    enable_shutdown_privilege()?;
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

fn enable_shutdown_privilege() -> Result<(), String> {
    use windows::core::w;
    use windows::Win32::Foundation::{CloseHandle, GetLastError, SetLastError, ERROR_NOT_ALL_ASSIGNED, ERROR_SUCCESS, HANDLE, LUID};
    use windows::Win32::Security::{AdjustTokenPrivileges, LookupPrivilegeValueW, LUID_AND_ATTRIBUTES, SE_PRIVILEGE_ENABLED, TOKEN_ADJUST_PRIVILEGES, TOKEN_PRIVILEGES, TOKEN_QUERY};
    use windows::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};
    unsafe {
        let mut tok = HANDLE::default();
        OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut tok).map_err(|e| format!("Không mở được token quyền tắt máy: {e}"))?;
        let res = (|| -> Result<(), String> {
            let mut luid = LUID::default();
            LookupPrivilegeValueW(PCWSTR::null(), w!("SeShutdownPrivilege"), &mut luid).map_err(|e| format!("Không tìm thấy quyền SeShutdownPrivilege: {e}"))?;
            let tp = TOKEN_PRIVILEGES { PrivilegeCount: 1, Privileges: [LUID_AND_ATTRIBUTES { Luid: luid, Attributes: SE_PRIVILEGE_ENABLED }] };
            SetLastError(ERROR_SUCCESS);
            AdjustTokenPrivileges(tok, false, Some(&tp), 0, None, None).map_err(|e| format!("Không bật được quyền SeShutdownPrivilege: {e}"))?;
            // AdjustTokenPrivileges có thể trả Ok nhưng không gán được quyền nào
            if GetLastError() == ERROR_NOT_ALL_ASSIGNED {
                return Err("Tài khoản không có quyền tắt máy (SeShutdownPrivilege)".into());
            }
            Ok(())
        })();
        let _ = CloseHandle(tok);
        res
    }
}

/// Cờ + lý do tắt máy (thuần, test được): Shutdown phải gồm cả EWX_POWEROFF; lý do planned-application.
pub fn exit_plan(kind: ExitKind) -> (windows::Win32::System::Shutdown::EXIT_WINDOWS_FLAGS, windows::Win32::System::Shutdown::SHUTDOWN_REASON, &'static str) {
    use windows::Win32::System::Shutdown::{EWX_LOGOFF, EWX_POWEROFF, EWX_REBOOT, EWX_SHUTDOWN, SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_APPLICATION, SHTDN_REASON_MINOR_OTHER, SHUTDOWN_REASON};
    let reason = SHUTDOWN_REASON(SHTDN_REASON_MAJOR_APPLICATION.0 | SHTDN_REASON_MINOR_OTHER.0 | SHTDN_REASON_FLAG_PLANNED.0);
    match kind {
        ExitKind::Logoff => (EWX_LOGOFF, reason, "đăng xuất"),
        ExitKind::Restart => (EWX_REBOOT, reason, "khởi động lại"),
        ExitKind::Shutdown => (EWX_SHUTDOWN | EWX_POWEROFF, reason, "tắt máy"),
    }
}

pub fn exit_windows(kind: ExitKind) -> Result<(), String> {
    use windows::Win32::System::Shutdown::ExitWindowsEx;
    enable_shutdown_privilege()?;
    let (flag, reason, what) = exit_plan(kind);
    unsafe { ExitWindowsEx(flag, reason).map_err(|e| format!("Không {what} được: {e}")) }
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_flags_include_poweroff_and_planned_reason() {
        use windows::Win32::System::Shutdown::{EWX_LOGOFF, EWX_POWEROFF, EWX_REBOOT, EWX_SHUTDOWN, SHTDN_REASON_FLAG_PLANNED, SHTDN_REASON_MAJOR_APPLICATION};
        let (flag, reason, what) = exit_plan(ExitKind::Shutdown);
        assert_eq!(flag.0 & EWX_SHUTDOWN.0, EWX_SHUTDOWN.0);
        assert_eq!(flag.0 & EWX_POWEROFF.0, EWX_POWEROFF.0, "tắt nguồn thật trên Windows hiện đại");
        assert_eq!(flag.0, EWX_SHUTDOWN.0 | EWX_POWEROFF.0);
        assert_eq!(what, "tắt máy");
        assert_eq!(reason.0 & SHTDN_REASON_MAJOR_APPLICATION.0, SHTDN_REASON_MAJOR_APPLICATION.0);
        assert_eq!(reason.0 & SHTDN_REASON_FLAG_PLANNED.0, SHTDN_REASON_FLAG_PLANNED.0);
        assert_ne!(reason.0, 0);
        let (fl, _, _) = exit_plan(ExitKind::Logoff);
        assert_eq!(fl.0, EWX_LOGOFF.0);
        let (fr, _, _) = exit_plan(ExitKind::Restart);
        assert_eq!(fr.0, EWX_REBOOT.0);
        assert_ne!(fl.0 & EWX_POWEROFF.0, EWX_POWEROFF.0);
        // hàm bật quyền không panic; trả Ok hoặc lỗi mô tả tiếng Việt khi máy hạn chế
        match enable_shutdown_privilege() {
            Ok(()) => {}
            Err(e) => assert!(!e.is_empty()),
        }
    }
}
