//! Win32 nhỏ cho vỏ GPUI: nhật ký đo, RAM tiến trình, màn hình theo điểm, giành foreground, icon khay, 1 bản chạy.

use std::io::Write as _;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{LazyLock, Mutex, OnceLock};

use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use windows::core::w;
use windows::Win32::Foundation::{GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HWND, LPARAM, POINT, RECT};
use windows::Win32::Graphics::Gdi::{ClientToScreen, GetMonitorInfoW, MonitorFromPoint, MONITORINFO, MONITOR_DEFAULTTONEAREST};
use windows::Win32::System::ProcessStatus::{EmptyWorkingSet, GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX};
use windows::Win32::System::Threading::{AttachThreadInput, CreateEventW, CreateMutexW, GetCurrentProcess, GetCurrentThreadId, SetEvent, WaitForSingleObject, INFINITE};
use windows::Win32::UI::HiDpi::{GetDpiForMonitor, MDT_EFFECTIVE_DPI};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_LBUTTON};
use windows::Win32::UI::WindowsAndMessaging::{
    BringWindowToTop, GetClientRect, GetCursorPos, GetWindowRect, GetForegroundWindow, GetSystemMetrics, GetWindowThreadProcessId, SetForegroundWindow, SM_CXSMICON,
};

// ---------------------------------------------------------------- nhật ký

static LOG: OnceLock<Mutex<std::fs::File>> = OnceLock::new();

/// `%LOCALAPPDATA%\S.ynk-rs\khay.log` (thư mục riêng của bản Rust, không lẫn tray.log của 0.9.0)
pub fn init_log() {
    let dir = std::path::PathBuf::from(std::env::var("LOCALAPPDATA").unwrap_or_else(|_| ".".into())).join("S.ynk-rs");
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(f) = std::fs::OpenOptions::new().create(true).append(true).open(dir.join("khay.log")) {
        let _ = LOG.set(Mutex::new(f));
    }
}

pub fn log(msg: impl AsRef<str>) {
    let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default();
    let line = format!("{}.{:03} {}\n", t.as_secs(), t.subsec_millis(), msg.as_ref());
    eprint!("{line}");
    if let Some(f) = LOG.get() {
        if let Ok(mut f) = f.lock() {
            let _ = f.write_all(line.as_bytes());
        }
    }
}

// ---------------------------------------------------------------- bộ nhớ

/// (private MB, working set MB) của chính tiến trình
pub fn mem_mb() -> (f64, f64) {
    unsafe {
        let mut c = PROCESS_MEMORY_COUNTERS_EX::default();
        let ok = GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut c as *mut _ as *mut PROCESS_MEMORY_COUNTERS,
            std::mem::size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32,
        );
        if ok.is_err() {
            return (0., 0.);
        }
        (c.PrivateUsage as f64 / 1048576., c.WorkingSetSize as f64 / 1048576.)
    }
}

/// Trả bớt trang nhớ cho Windows khi chỉ còn icon khay (GĐ 0: 21 MB → 0,7 MB).
pub fn trim() {
    unsafe {
        let _ = EmptyWorkingSet(GetCurrentProcess());
    }
}

/// thời gian CPU (người dùng + nhân) của tiến trình, giây
pub fn cpu_time() -> f64 {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetProcessTimes;
    let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default());
    unsafe {
        if GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u).is_err() {
            return 0.;
        }
    }
    let f = |t: FILETIME| ((t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64) as f64 / 1e7;
    f(k) + f(u)
}

/// (% của 1 luồng, % cả máy) từ mốc (cpu_time, lúc đo)
pub fn cpu_pct(c0: f64, t0: std::time::Instant) -> (f64, f64) {
    let one = (cpu_time() - c0) / t0.elapsed().as_secs_f64() * 100.;
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1) as f64;
    (one, one / n)
}

// ---------------------------------------------------------------- màn hình

pub struct Mon {
    /// toàn màn, px vật lý
    pub full: RECT,
    /// vùng làm việc (trừ thanh tác vụ), px vật lý
    pub work: RECT,
    /// tỉ lệ (DPI / 96)
    pub scale: f32,
}

/// Màn hình chứa điểm (px vật lý); không có điểm → điểm con trỏ chuột.
pub fn monitor_at(pt: Option<(i32, i32)>) -> Option<Mon> {
    unsafe {
        let p = match pt {
            Some((x, y)) => POINT { x, y },
            None => {
                let mut p = POINT::default();
                GetCursorPos(&mut p).ok()?;
                p
            }
        };
        let hm = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
        if !GetMonitorInfoW(hm, &mut mi).as_bool() {
            return None;
        }
        let (mut dx, mut dy) = (96u32, 96u32);
        let scale = if GetDpiForMonitor(hm, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok() { dx as f32 / 96. } else { 1. };
        Some(Mon { full: mi.rcMonitor, work: mi.rcWork, scale })
    }
}

pub fn cursor() -> (i32, i32) {
    let mut p = POINT::default();
    unsafe {
        let _ = GetCursorPos(&mut p);
    }
    (p.x, p.y)
}

pub fn lbutton_down() -> bool {
    unsafe { (GetAsyncKeyState(VK_LBUTTON.0 as i32) as u16 & 0x8000) != 0 }
}

/// Danh sách mọi màn hình (vùng toàn màn + vùng làm việc, px vật lý, tỉ lệ DPI).
pub fn monitors() -> Vec<Mon> {
    unsafe extern "system" fn enum_cb(hm: windows::Win32::Graphics::Gdi::HMONITOR, _: windows::Win32::Graphics::Gdi::HDC, _: *mut RECT, lp: LPARAM) -> windows::core::BOOL {
        let v = &mut *(lp.0 as *mut Vec<windows::Win32::Graphics::Gdi::HMONITOR>);
        v.push(hm);
        windows::core::BOOL(1)
    }
    let mut v: Vec<windows::Win32::Graphics::Gdi::HMONITOR> = Vec::new();
    unsafe {
        let _ = windows::Win32::Graphics::Gdi::EnumDisplayMonitors(None, None, Some(enum_cb), LPARAM(&mut v as *mut _ as isize));
    }
    let mut out = Vec::new();
    for hm in v {
        unsafe {
            let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
            if !GetMonitorInfoW(hm, &mut mi).as_bool() {
                continue;
            }
            let (mut dx, mut dy) = (96u32, 96u32);
            let scale = if GetDpiForMonitor(hm, MDT_EFFECTIVE_DPI, &mut dx, &mut dy).is_ok() { dx as f32 / 96. } else { 1. };
            out.push(Mon { full: mi.rcMonitor, work: mi.rcWork, scale });
        }
    }
    out
}

fn class_is_shell(h: HWND) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetClassNameW, GetShellWindow};
    unsafe {
        if h == GetShellWindow() {
            return true;
        }
        let mut buf = [0u16; 64];
        let n = GetClassNameW(h, &mut buf);
        if n <= 0 {
            return false;
        }
        let c = String::from_utf16_lossy(&buf[..n as usize]);
        matches!(c.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd")
    }
}

/// Cửa sổ đang focus TRƯỚC khi Spotlight mở (bỏ qua desktop / taskbar / cửa sổ của chính S.ynk).
pub fn foreground_hwnd() -> Option<isize> {
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::IsWindow;
    unsafe {
        let h = GetForegroundWindow();
        if h.0.is_null() || !IsWindow(Some(h)).as_bool() || class_is_shell(h) {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        if pid == 0 || pid == GetCurrentProcessId() {
            return None;
        }
        Some(h.0 as isize)
    }
}

/// Cửa sổ đích còn hợp lệ để dán / xếp không (còn sống, không phải desktop/taskbar/của S.ynk).
pub fn valid_target(raw: isize) -> bool {
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::Win32::UI::WindowsAndMessaging::{IsWindow, IsWindowVisible};
    if raw == 0 {
        return false;
    }
    let h = HWND(raw as *mut core::ffi::c_void);
    unsafe {
        if !IsWindow(Some(h)).as_bool() || !IsWindowVisible(h).as_bool() || class_is_shell(h) {
            return false;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(h, Some(&mut pid));
        pid != 0 && pid != GetCurrentProcessId()
    }
}

pub fn show_front_raw(raw: isize) {
    if raw != 0 {
        show_front(HWND(raw as *mut core::ffi::c_void));
    }
}

/// Đủ điều kiện gửi Ctrl+V: đích còn hợp lệ và vẫn đang foreground (thuần, test được).
pub fn can_send_paste(target_valid: bool, target_foreground: bool) -> bool {
    target_valid && target_foreground
}

/// Cửa sổ `raw` hiện có đúng là cửa sổ foreground không (để kiểm tra lại ngay trước khi dán).
pub fn is_foreground(raw: isize) -> bool {
    use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsWindow};
    if raw == 0 {
        return false;
    }
    let h = HWND(raw as *mut core::ffi::c_void);
    unsafe { GetForegroundWindow() == h && IsWindow(Some(h)).as_bool() }
}

/// Gửi tổ hợp Ctrl+V bằng SendInput (dán vào cửa sổ đích vừa được đưa lên trước).
/// Trả `true` nếu gửi đủ 4 sự kiện.
pub fn send_ctrl_v() -> bool {
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY};
    let ev = |vk: VIRTUAL_KEY, up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
    };
    let ctrl = VIRTUAL_KEY(0x11);
    let v = VIRTUAL_KEY(0x56);
    let seq = [ev(ctrl, false), ev(v, false), ev(v, true), ev(ctrl, true)];
    let sent = unsafe { SendInput(&seq, std::mem::size_of::<INPUT>() as i32) };
    sent == seq.len() as u32
}

// ---------------------------------------------------------------- cửa sổ

pub fn hwnd_of(window: &gpui_kit::Window) -> Option<HWND> {
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(HWND(h.hwnd.get() as *mut _)),
        _ => None,
    }
}

/// (vùng vẽ theo toạ độ màn hình, khung cửa sổ) — px vật lý
pub fn client_and_window_rect(h: HWND) -> Option<(RECT, RECT)> {
    unsafe {
        let (mut c, mut w) = (RECT::default(), RECT::default());
        GetClientRect(h, &mut c).ok()?;
        GetWindowRect(h, &mut w).ok()?;
        let mut p = POINT::default();
        if !ClientToScreen(h, &mut p).as_bool() {
            return None;
        }
        Some((RECT { left: p.x, top: p.y, right: p.x + c.right, bottom: p.y + c.bottom }, w))
    }
}

/// Giành foreground chắc ăn (Windows hay chặn SetForegroundWindow của app nền) — như khay.rs bản Tauri.
pub fn force_front(h: HWND) {
    unsafe {
        let fg = GetForegroundWindow();
        if fg == h {
            return;
        }
        let ft = GetWindowThreadProcessId(fg, None);
        let me = GetCurrentThreadId();
        let attach = ft != 0 && ft != me;
        if attach {
            let _ = AttachThreadInput(me, ft, true);
        }
        let _ = BringWindowToTop(h);
        let _ = SetForegroundWindow(h);
        if attach {
            let _ = AttachThreadInput(me, ft, false);
        }
    }
}

/// 1.0.7 — Hiện cửa sổ chính chắc ăn: đang thu nhỏ → khôi phục; đang ẩn → hiện; rồi giành foreground.
/// Windows chặn SetForegroundWindow của app nền (S.ynk sống dưới khay) → nhấn-nhả Alt giả (cách các app khay hay dùng,
/// Windows coi như có phím vừa bấm nên cho đổi foreground) + AttachThreadInput như [`force_front`].
pub fn show_front(h: HWND) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{keybd_event, KEYEVENTF_EXTENDEDKEY, KEYEVENTF_KEYUP, VK_MENU};
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, IsWindowVisible, ShowWindow, SW_RESTORE, SW_SHOW};
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_RESTORE);
        } else if !IsWindowVisible(h).as_bool() {
            let _ = ShowWindow(h, SW_SHOW);
        }
        if GetForegroundWindow() != h {
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_EXTENDEDKEY, 0);
            keybd_event(VK_MENU.0 as u8, 0, KEYEVENTF_EXTENDEDKEY | KEYEVENTF_KEYUP, 0);
        }
    }
    force_front(h);
}

/// Mở lại cửa sổ đang thu nhỏ mà không giành tiêu điểm (dùng khi tự chụp).
pub fn unminimize(raw: isize) {
    let h = HWND(raw as *mut core::ffi::c_void);
    use windows::Win32::UI::WindowsAndMessaging::{IsIconic, ShowWindow, SW_SHOWNOACTIVATE};
    unsafe {
        if IsIconic(h).as_bool() {
            let _ = ShowWindow(h, SW_SHOWNOACTIVATE);
        }
    }
}

/// Hộp thông báo Windows (dùng khi chưa có cửa sổ GPUI).
pub fn tell_user(msg: &str) {
    use windows::core::HSTRING;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK, MB_SETFOREGROUND};
    unsafe {
        let _ = MessageBoxW(None, &HSTRING::from(msg), &HSTRING::from("S.ynk"), MB_OK | MB_ICONINFORMATION | MB_SETFOREGROUND);
    }
}

// ---------------------------------------------------------------- 1 bản chạy

/// Giữ mutex suốt đời app; None = đã có bản khác đang chạy.
/// Tên riêng của bản Rust → chạy song song được với S.ynk 0.9.0 đã cài trong lúc chuyển.
/// 1.0.7: tạo mutex lỗi vì lý do khác (vd bị từ chối quyền do bản kia chạy admin) vẫn coi là "đã có bản chạy"
/// nhưng ghi rõ vào log.
pub fn single_instance() -> Option<HANDLE> {
    unsafe {
        let h = match CreateMutexW(None, true, w!("Local\\S.ynk-rs-1")) {
            Ok(h) => h,
            Err(e) => {
                log(format!("tao mutex 1 ban loi: {e} (ban dang chay co the la quyen admin)"));
                return None;
            }
        };
        if GetLastError() == ERROR_ALREADY_EXISTS {
            return None;
        }
        Some(h)
    }
}

/// Bản chạy sau (lối tắt Start menu, bấm đúp exe) báo bản đang chạy mở cửa sổ chính rồi thoát.
/// 1.0.7: bản chạy sau là tiến trình người dùng vừa bấm (đang có quyền foreground) → nhường quyền đó cho mọi tiến trình
/// (AllowSetForegroundWindow) trước khi báo, để cửa sổ chính của bản đang chạy được nhảy lên trước ngay lần bấm đầu.
/// Trả false nếu không báo được (vd bản đang chạy là quyền admin) — để bản chạy sau báo người dùng.
pub fn signal_open() -> bool {
    use windows::Win32::System::Threading::{OpenEventW, EVENT_MODIFY_STATE, SYNCHRONIZATION_SYNCHRONIZE};
    use windows::Win32::UI::WindowsAndMessaging::{AllowSetForegroundWindow, ASFW_ANY};
    unsafe {
        let _ = AllowSetForegroundWindow(ASFW_ANY);
        // mở event có sẵn của bản đang chạy (không tự tạo — tự tạo thì không ai nghe, tưởng là đã báo)
        let h = match OpenEventW(EVENT_MODIFY_STATE | SYNCHRONIZATION_SYNCHRONIZE, false, w!("Local\\S.ynk-rs-open")) {
            Ok(h) => h,
            Err(e) => {
                log(format!("bao ban dang chay mo cua so LOI: {e}"));
                return false;
            }
        };
        let ok = SetEvent(h).is_ok();
        let _ = windows::Win32::Foundation::CloseHandle(h);
        ok
    }
}

/// Bản đang chạy: luồng nền chờ tín hiệu "mở cửa sổ chính" từ bản chạy sau.
pub fn watch_open(f: impl Fn() + Send + 'static) {
    // tạo event NGAY (trước khi luồng chạy) để bản chạy sau mở sớm cũng thấy
    let Ok(h) = (unsafe { CreateEventW(None, false, false, w!("Local\\S.ynk-rs-open")) }) else {
        log("tao event mo cua so loi → bam lai exe se khong mo duoc cua so");
        return;
    };
    let h = h.0 as usize;
    std::thread::spawn(move || unsafe {
        loop {
            WaitForSingleObject(HANDLE(h as _), INFINITE);
            f();
        }
    });
}

// ---------------------------------------------------------------- icon khay

/// Icon khay từ icon.ico của app (các mục là PNG 16…256): chọn mục khớp cỡ icon nhỏ của hệ thống
/// (16 ở 100 %, 20 ở 125 %, 24 ở 150 %, 32 ở 200 %), mục không khớp thì lấy mục lớn hơn gần nhất.
pub fn tray_icon() -> Option<tray_icon::Icon> {
    const ICO: &[u8] = include_bytes!("../synk.ico");
    let want = unsafe { GetSystemMetrics(SM_CXSMICON) }.max(16) as u32;
    let n = u16::from_le_bytes([ICO[4], ICO[5]]) as usize;
    let mut best: Option<(u32, usize, usize)> = None; // (cỡ, offset, len)
    for i in 0..n {
        let e = 6 + i * 16;
        let sz = if ICO[e] == 0 { 256 } else { ICO[e] as u32 };
        let len = u32::from_le_bytes(ICO[e + 8..e + 12].try_into().ok()?) as usize;
        let off = u32::from_le_bytes(ICO[e + 12..e + 16].try_into().ok()?) as usize;
        let better = match best {
            None => true,
            Some((b, _, _)) => (sz >= want && (b < want || sz < b)) || (b < want && sz > b),
        };
        if better {
            best = Some((sz, off, len));
        }
    }
    let (_, off, len) = best?;
    let data = ICO.get(off..off + len)?;
    if !data.starts_with(b"\x89PNG") {
        return None;
    }
    let mut dec = png::Decoder::new(std::io::Cursor::new(data));
    dec.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = dec.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()?];
    let info = r.next_frame(&mut buf).ok()?;
    buf.truncate(info.buffer_size());
    let rgba = match info.color_type {
        png::ColorType::Rgba => buf,
        png::ColorType::Rgb => buf.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect(),
        _ => return None,
    };
    tray_icon::Icon::from_rgba(rgba, info.width, info.height).ok()
}

/// 1.0.25 (sửa lề đen): cửa sổ không viền vẫn giữ khung phi-khách-hàng của Windows — 8 px trái/phải/dưới (0 ở trên)
/// nên app thụt vào trong một viền đen không đều. Trả WM_NCCALCSIZE = 0 để vùng vẽ phủ kín cửa sổ; lúc phóng to
/// thì trả vùng làm việc của màn hình (không tràn ra ngoài viền màn hình). Gọi 1 lần sau khi mở cửa sổ.
pub fn fill_client(h: HWND) {
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    use windows::Win32::UI::Input::KeyboardAndMouse::ReleaseCapture;
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        IsZoomed, NCCALCSIZE_PARAMS, SendMessageW, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, SC_SIZE, WM_NCCALCSIZE,
        WM_NCLBUTTONDOWN, WM_SYSCOMMAND,
    };
    unsafe extern "system" fn proc(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
        // Không còn khung phi-khách-hàng: GPUI tự xử lý WM_NCLBUTTONDOWN như chuột thường (nuốt mất việc đổi cỡ).
        // Tự mở vòng đổi cỡ của Windows cho 8 hướng cạnh/góc.
        if msg == WM_NCLBUTTONDOWN {
            let dir = match wp.0 as u32 {
                HTLEFT => 1,
                HTRIGHT => 2,
                HTTOP => 3,
                HTTOPLEFT => 4,
                HTTOPRIGHT => 5,
                HTBOTTOM => 6,
                HTBOTTOMLEFT => 7,
                HTBOTTOMRIGHT => 8,
                _ => 0,
            };
            if dir != 0 {
                unsafe {
                    let _ = ReleaseCapture();
                    SendMessageW(hw, WM_SYSCOMMAND, Some(WPARAM(SC_SIZE as usize + dir)), Some(LPARAM(0)));
                }
                return LRESULT(0);
            }
        }
        if msg == WM_NCCALCSIZE && wp.0 != 0 {
            if unsafe { IsZoomed(hw) }.as_bool() {
                let mut mi = MONITORINFO { cbSize: std::mem::size_of::<MONITORINFO>() as u32, ..Default::default() };
                if unsafe { GetMonitorInfoW(MonitorFromWindow(hw, MONITOR_DEFAULTTONEAREST), &mut mi) }.as_bool() {
                    let p = lp.0 as *mut NCCALCSIZE_PARAMS;
                    if !p.is_null() {
                        unsafe { (*p).rgrc[0] = mi.rcWork };
                    }
                }
            }
            return LRESULT(0);
        }
        unsafe { DefSubclassProc(hw, msg, wp, lp) }
    }
    let ok = unsafe { SetWindowSubclass(h, Some(proc), 0x5359_4e4c, 0) }.as_bool();
    // bắt Windows tính lại khung ngay: vùng vẽ rộng thêm 8 px mỗi bên → gửi WM_SIZE để GPUI dựng lại bố cục
    unsafe {
        use windows::Win32::UI::WindowsAndMessaging::{SetWindowPos, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER};
        let _ = SetWindowPos(h, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOSIZE | SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE);
    }
    log(format!("lap kin cua so: {}", if ok { "bat" } else { "LOI" }));
}

/// Cửa sổ không viền (titlebar: None): GPUI chỉ nhận cạnh TRÊN để đổi cỡ → gắn subclass trả HTLEFT/HTRIGHT/HTBOTTOM/góc
/// ở mép 6 px (góc 14 px). Phóng to thì bỏ qua. Gọi 1 lần sau khi mở cửa sổ.
pub fn enable_edge_resize(h: HWND) {
    use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
    use windows::Win32::UI::Shell::{DefSubclassProc, SetWindowSubclass};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetWindowRect, IsZoomed, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, WM_NCHITTEST,
    };
    unsafe extern "system" fn proc(hw: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
        if msg == WM_NCHITTEST && !unsafe { IsZoomed(hw) }.as_bool() {
            let (x, y) = ((lp.0 & 0xffff) as i16 as i32, ((lp.0 >> 16) & 0xffff) as i16 as i32);
            let mut r = RECT::default();
            if unsafe { GetWindowRect(hw, &mut r) }.is_ok() {
                let k = (unsafe { windows::Win32::UI::HiDpi::GetDpiForWindow(hw) } as f32 / 96.0).max(1.0);
                let (e, c) = ((6.0 * k) as i32, (14.0 * k) as i32);
                let (l, t, rt, b) = (x - r.left, y - r.top, r.right - 1 - x, r.bottom - 1 - y);
                if l >= 0 && t >= 0 && rt >= 0 && b >= 0 {
                    let code = if l < c && t < c && (l < e || t < e) {
                        HTTOPLEFT
                    } else if rt < c && t < c && (rt < e || t < e) {
                        HTTOPRIGHT
                    } else if l < c && b < c && (l < e || b < e) {
                        HTBOTTOMLEFT
                    } else if rt < c && b < c && (rt < e || b < e) {
                        HTBOTTOMRIGHT
                    } else if l < e {
                        HTLEFT
                    } else if rt < e {
                        HTRIGHT
                    } else if t < e {
                        HTTOP
                    } else if b < e {
                        HTBOTTOM
                    } else {
                        0
                    };
                    if code != 0 {
                        return LRESULT(code as isize);
                    }
                }
            }
        }
        unsafe { DefSubclassProc(hw, msg, wp, lp) }
    }
    let ok = unsafe { SetWindowSubclass(h, Some(proc), 0x5359_4e4b, 0) }.as_bool();
    log(format!("doi co 4 canh: {}", if ok { "bat" } else { "LOI" }));
}

/// Một tổ hợp phím toàn máy (vd `Win+Shift+S`, `Ctrl+Alt+F2`, `PrtSc`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Hotkey {
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub win: bool,
    pub vk: u32,
}

fn parse_key(tok: &str) -> Option<u32> {
    let t = tok.trim().to_ascii_lowercase();
    if t.len() == 1 {
        let c = t.chars().next()?;
        if c.is_ascii_alphabetic() {
            return Some(c.to_ascii_uppercase() as u32);
        }
        if c.is_ascii_digit() {
            return Some(c as u32);
        }
    }
    if let Some(n) = t.strip_prefix('f').and_then(|x| x.parse::<u32>().ok()) {
        if (1..=24).contains(&n) {
            return Some(0x70 + n - 1);
        }
    }
    Some(match t.as_str() {
        "prtsc" | "printscreen" | "printscreen" | "snapshot" => 0x2C,
        "space" => 0x20,
        "tab" => 0x09,
        "enter" => 0x0D,
        "backspace" => 0x08,
        "esc" | "escape" => 0x1B,
        "insert" | "ins" => 0x2D,
        "delete" | "del" => 0x2E,
        "home" => 0x24,
        "end" => 0x23,
        "pgup" | "pageup" => 0x21,
        "pgdn" | "pagedown" => 0x22,
        "up" => 0x26,
        "down" => 0x28,
        "left" => 0x25,
        "right" => 0x27,
        "pause" => 0x13,
        "scrolllock" => 0x91,
        "numlock" => 0x90,
        _ => return None,
    })
}

fn key_name(vk: u32) -> String {
    if (0x41..=0x5A).contains(&vk) {
        ((vk as u8) as char).to_string()
    } else if (0x30..=0x39).contains(&vk) {
        ((vk as u8) as char).to_string()
    } else if (0x70..=0x87).contains(&vk) {
        format!("F{}", vk - 0x70 + 1)
    } else {
        match vk {
            0x2C => "PrtSc".into(),
            0x20 => "Space".into(),
            0x09 => "Tab".into(),
            0x0D => "Enter".into(),
            0x08 => "Backspace".into(),
            0x2D => "Insert".into(),
            0x2E => "Delete".into(),
            0x24 => "Home".into(),
            0x23 => "End".into(),
            0x21 => "PgUp".into(),
            0x22 => "PgDn".into(),
            0x26 => "Up".into(),
            0x28 => "Down".into(),
            0x25 => "Left".into(),
            0x27 => "Right".into(),
            0x13 => "Pause".into(),
            0x91 => "ScrollLock".into(),
            0x90 => "NumLock".into(),
            _ => format!("VK{vk:02X}"),
        }
    }
}

fn is_modifier(vk: u32) -> bool {
    matches!(vk, 0x10 | 0x11 | 0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

impl Hotkey {
    pub fn parse(s: &str) -> Option<Hotkey> {
        let mut h = Hotkey { ctrl: false, alt: false, shift: false, win: false, vk: 0 };
        let mut key: Option<u32> = None;
        for part in s.split('+').map(str::trim).filter(|x| !x.is_empty()) {
            match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => h.ctrl = true,
                "alt" | "menu" => h.alt = true,
                "shift" => h.shift = true,
                "win" | "super" | "meta" => h.win = true,
                _ => {
                    if key.is_some() {
                        return None;
                    }
                    key = Some(parse_key(part)?);
                }
            }
        }
        h.vk = key?;
        Some(h)
    }
    pub fn display(&self) -> String {
        let mut v = Vec::new();
        if self.win {
            v.push("Win".to_string());
        }
        if self.ctrl {
            v.push("Ctrl".to_string());
        }
        if self.alt {
            v.push("Alt".to_string());
        }
        if self.shift {
            v.push("Shift".to_string());
        }
        v.push(key_name(self.vk));
        v.join("+")
    }
    pub fn tokens(&self) -> Vec<String> {
        let mut v = Vec::new();
        if self.win {
            v.push("Win".into());
        }
        if self.ctrl {
            v.push("Ctrl".into());
        }
        if self.alt {
            v.push("Alt".into());
        }
        if self.shift {
            v.push("Shift".into());
        }
        v.push(key_name(self.vk));
        v
    }
    pub fn matches(&self, vk: u32, ctrl: bool, alt: bool, shift: bool, win: bool) -> bool {
        self.vk == vk && self.ctrl == ctrl && self.alt == alt && self.shift == shift && self.win == win
    }
}

/// Tổ hợp hợp lệ: có ít nhất 1 phím bổ trợ, hoặc là F1–F24 / PrtSc.
pub fn valid_hotkey(combo: &str) -> Result<(), String> {
    let h = Hotkey::parse(combo).ok_or_else(|| format!("Không hiểu tổ hợp “{combo}”"))?;
    if h.vk == 0x1B {
        return Err("Esc dùng để huỷ".into());
    }
    if !(h.ctrl || h.alt || h.shift || h.win || (0x70..=0x87).contains(&h.vk) || h.vk == 0x2C) {
        return Err("Cần kèm Ctrl / Alt / Shift / Win — trừ F1–F24, PrtSc".into());
    }
    Ok(())
}

/// Các mảnh để vẽ bàn phím cho một tổ hợp (rỗng nếu chưa đặt).
pub fn combo_tokens(combo: &str) -> Vec<String> {
    Hotkey::parse(combo).map(|h| h.tokens()).unwrap_or_default()
}

pub const HOTKEY_SLOTS: [(&str, &str); 6] = [
    ("cap", "Win+Shift+S"),
    ("full", ""),
    ("rec", "Win+Shift+R"),
    ("hut", "Win+Shift+C"),
    ("home", "Win+Shift+E"),
    // Spotlight: Alt + Space (mặc định; hook nuốt phím để Windows không mở system menu)
    ("spot", "Alt+Space"),
];

fn setting_key(slot: &str) -> String {
    format!("hk_{slot}")
}

pub fn hotkey_setting(slot: &str) -> String {
    let default = HOTKEY_SLOTS.iter().find(|(s, _)| *s == slot).map(|x| x.1).unwrap_or("");
    synk_core::settings::setting(&setting_key(slot)).unwrap_or_else(|| default.to_string())
}

pub fn set_hotkey_setting(slot: &str, combo: &str) {
    synk_core::settings::set_setting(&setting_key(slot), combo);
    reload_hotkeys();
}

/// Đặt `combo` cho `slot`; chức năng khác đang dùng đúng tổ hợp đó thì bị gỡ phím. Trả về tên các chức năng bị gỡ.
pub fn take_hotkey(slot: &str, combo: &str) -> Vec<&'static str> {
    let want = combo_tokens(combo);
    let mut lost = vec![];
    for (s, _) in HOTKEY_SLOTS {
        if s != slot && !want.is_empty() && combo_tokens(&hotkey_setting(s)) == want {
            synk_core::settings::set_setting(&setting_key(s), "");
            lost.push(match s {
                "cap" => "Chụp vùng",
                "full" => "Chụp toàn màn hình",
                "rec" => "Quay màn hình",
                "hut" => "Hút màu",
                "home" => "Mở Trang chủ",
                _ => "Spotlight",
            });
        }
    }
    set_hotkey_setting(slot, combo);
    lost
}

/// Thôi chờ tổ hợp phím mới.
pub fn stop_capture_hotkey() {
    *HK_CAPTURE.lock().unwrap() = None;
}

static HK_CFG: LazyLock<Mutex<Vec<(&'static str, Hotkey)>>> = LazyLock::new(|| Mutex::new(Vec::new()));
static HK_CAPTURE: LazyLock<Mutex<Option<async_channel::Sender<String>>>> = LazyLock::new(|| Mutex::new(None));

/// Nạp lại 6 phím tắt từ `chup.txt` (`hk_cap`, `hk_full`, `hk_rec`, `hk_hut`, `hk_home`, `hk_spot`).
pub fn reload_hotkeys() {
    let mut v = Vec::new();
    for (slot, default) in HOTKEY_SLOTS {
        let raw = synk_core::settings::setting(&setting_key(slot)).unwrap_or_else(|| default.to_string());
        let raw = raw.trim();
        if raw.is_empty() {
            continue;
        }
        if let Some(h) = Hotkey::parse(raw) {
            let action: &'static str = match slot {
                "cap" => "chup",
                "full" => "full",
                "rec" => "quay",
                "hut" => "hut",
                "spot" => "spotlight",
                _ => "eject",
            };
            v.push((action, h));
        }
    }
    *HK_CFG.lock().unwrap() = v;
}

/// Bắt tổ hợp phím tiếp theo cho giao diện (gửi chuỗi combo; "cancel" khi bấm Esc).
pub fn capture_hotkey(tx: async_channel::Sender<String>) {
    *HK_CAPTURE.lock().unwrap() = Some(tx);
}

/// Quyết định của hook cho một phím nhấn xuống: (hành động, có Win?, có Alt?).
fn hook_keydown_match(cfg: &[(&'static str, Hotkey)], vk: u32, ctrl: bool, alt: bool, shift: bool, win: bool) -> Option<(&'static str, bool, bool)> {
    if vk == 0x2C && !ctrl && !alt && !shift && !win {
        return Some(("chup", false, false));
    }
    cfg.iter()
        .find(|(_, h)| h.matches(vk, ctrl, alt, shift, win))
        .map(|(a, h)| (*a, h.win, h.alt))
}

static SWALLOW_UP_VK: AtomicU32 = AtomicU32::new(0);

fn swallow_following_keyup(vk: u32) {
    SWALLOW_UP_VK.store(vk, Ordering::Relaxed);
}

/// Nuốt phím nhả của phím chính vừa kích hoạt (vd Space sau Alt+Space). Không nuốt phím bổ trợ:
/// nuốt Alt nhả trong WH_KEYBOARD_LL làm Windows tưởng Alt còn giữ (kẹt Alt) và Spotlight bỏ gõ phím.
/// Thay vào đó, khi tổ hợp có Win/Alt, hook gửi phím "ma" 0xE8 (#MenuMaskKey) để chặn menu hệ thống.
fn should_swallow_keyup(vk: u32) -> bool {
    !is_modifier(vk) && SWALLOW_UP_VK.swap(0, Ordering::Relaxed) == vk
}

/// Phím toàn máy (hook bàn phím mức thấp): PrtSc → chụp; các phím tắt đổi được lưu trong `chup.txt`
/// (`hk_cap` / `hk_full` / `hk_rec` / `hk_hut` / `hk_home` / `hk_spot`). Gọi `f` (ở luồng hook — chỉ gửi tin, đừng làm nặng) rồi nuốt phím.
/// Tắt bằng khoá `hotkey=0` trong chup.txt. Gọi 1 lần lúc khởi động.
pub fn watch_capture_keys(f: impl Fn(&'static str) + Send + Sync + 'static) {
    use windows::Win32::UI::Input::KeyboardAndMouse::{SendInput, INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYBD_EVENT_FLAGS, KEYEVENTF_KEYUP, VIRTUAL_KEY};
    use windows::Win32::UI::WindowsAndMessaging::{CallNextHookEx, GetMessageW, SetWindowsHookExW, HHOOK, KBDLLHOOKSTRUCT, MSG, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_SYSKEYDOWN, WM_SYSKEYUP};
    static CB: OnceLock<Box<dyn Fn(&'static str) + Send + Sync>> = OnceLock::new();
    let _ = CB.set(Box::new(f));
    reload_hotkeys();
    unsafe extern "system" fn hook(code: i32, wp: windows::Win32::Foundation::WPARAM, lp: windows::Win32::Foundation::LPARAM) -> windows::Win32::Foundation::LRESULT {
        if code >= 0 {
            let msg = wp.0 as u32;
            let k = unsafe { &*(lp.0 as *const KBDLLHOOKSTRUCT) };
            if msg == WM_KEYUP || msg == WM_SYSKEYUP {
                if should_swallow_keyup(k.vkCode) {
                    return windows::Win32::Foundation::LRESULT(1);
                }
            }
            if msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN {
                let down = |vk: u32| unsafe { windows::Win32::UI::Input::KeyboardAndMouse::GetAsyncKeyState(vk as i32) } < 0;
                // đang chờ người dùng bấm tổ hợp mới → ghi lại, không để lọt phím
                {
                    let mut g = HK_CAPTURE.lock().unwrap();
                    if let Some(tx) = g.as_ref() {
                        if k.vkCode == 0x1B {
                            let _ = tx.try_send("cancel".into());
                            *g = None;
                            return windows::Win32::Foundation::LRESULT(1);
                        }
                        if !is_modifier(k.vkCode) {
                            let ctrl = down(0x11);
                            let alt = down(0x12);
                            let shift = down(0x10);
                            let win = down(0x5B) || down(0x5C);
                            let h = Hotkey { ctrl, alt, shift, win, vk: k.vkCode };
                            let _ = tx.try_send(h.display());
                            *g = None;
                            if win {
                                let key = |up: bool| INPUT {
                                    r#type: INPUT_KEYBOARD,
                                    Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
                                };
                                SendInput(&[key(false), key(true)], std::mem::size_of::<INPUT>() as i32);
                            }
                            return windows::Win32::Foundation::LRESULT(1);
                        }
                        return windows::Win32::Foundation::LRESULT(1);
                    }
                }
                let on = synk_core::settings::setting("hotkey").map(|v| v != "0").unwrap_or(true);
                if !on {
                    return CallNextHookEx(None::<HHOOK>, code, wp, lp);
                }
                let ctrl = down(0x11);
                let alt = down(0x12);
                let shift = down(0x10);
                let win = down(0x5B) || down(0x5C);
                let found = {
                    let cfg = HK_CFG.lock().unwrap();
                    hook_keydown_match(&cfg, k.vkCode, ctrl, alt, shift, win)
                };
                if let Some((action, has_win, has_alt)) = found {
                    if let Some(cb) = CB.get() {
                        cb(action);
                    }
                    swallow_following_keyup(k.vkCode);
                    if has_win || has_alt {
                        // phím "ma" 0xE8 (#MenuMaskKey) chen vào giữa để nhả Win không mở Start menu
                        // và nhả Alt đơn (sau Alt+Space) không kích hoạt menu hệ thống
                        let key = |up: bool| INPUT {
                            r#type: INPUT_KEYBOARD,
                            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: VIRTUAL_KEY(0xE8), dwFlags: if up { KEYEVENTF_KEYUP } else { KEYBD_EVENT_FLAGS(0) }, ..Default::default() } },
                        };
                        unsafe { SendInput(&[key(false), key(true)], std::mem::size_of::<INPUT>() as i32) };
                    }
                    return windows::Win32::Foundation::LRESULT(1);
                }
            }
        }
        unsafe { CallNextHookEx(None::<HHOOK>, code, wp, lp) }
    }
    std::thread::spawn(|| unsafe {
        match SetWindowsHookExW(WH_KEYBOARD_LL, Some(hook), None, 0) {
            Ok(_) => {
                log("phim toan may: hook bat");
                let mut m = MSG::default();
                while GetMessageW(&mut m, None, 0, 0).as_bool() {}
            }
            Err(e) => log(format!("phim chup: khong cai duoc hook: {e}")),
        }
    });
}

/// Cửa sổ tự vẽ góc bo 28 px: tắt bo góc + bóng đổ vuông của DWM (Win 11) — nếu không, 4 góc hiện khối tối đè lên nền.
pub fn flat_corners(h: HWND) {
    use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_NCRENDERING_POLICY, DWMWA_WINDOW_CORNER_PREFERENCE};
    if std::env::var_os("SYNK_NOFLAT").is_some() {
        return;
    }
    unsafe {
        let pref: u32 = 1; // DWMWCP_DONOTROUND
        let r1 = DwmSetWindowAttribute(h, DWMWA_WINDOW_CORNER_PREFERENCE, &pref as *const _ as *const _, 4);
        let pol: u32 = 1; // DWMNCRP_DISABLED
        let r2 = DwmSetWindowAttribute(h, DWMWA_NCRENDERING_POLICY, &pol as *const _ as *const _, 4);
        log(format!("goc cua so: bo={:?} bong={:?}", r1.is_ok(), r2.is_ok()));
    }
}

/// 1.0.11 — cắt cửa sổ khay theo góc bo (vùng vẽ lùi 1 px, bo `r` px logic): ngoài góc bo không còn điểm ảnh nào,
/// kể cả lớp mờ / bóng của Windows 11. Gọi lại sau mỗi lần đổi cỡ.
pub fn round_region(h: HWND, r: f32, scale: f32) {
    pill_region(h, 0., r, scale);
}

/// Như [`round_region`] nhưng bỏ thêm `skip` px logic ở mép trái (thẻ quay đang thu gọn): phần đó không vẽ, không ăn chuột.
pub fn pill_region(h: HWND, skip: f32, r: f32, scale: f32) {
    use windows::Win32::Graphics::Gdi::{CreateRoundRectRgn, SetWindowRgn};
    let Some((c, w)) = client_and_window_rect(h) else { return };
    let (dl, dt) = (c.left - w.left, c.top - w.top);
    let (cw, ch) = (c.right - c.left, c.bottom - c.top);
    let i = scale.round().max(1.) as i32;
    let d = (2. * r * scale).round() as i32;
    unsafe {
        let rgn = CreateRoundRectRgn(dl + i + (skip * scale).round() as i32, dt + i, dl + cw - i + 1, dt + ch - i + 1, d, d);
        let _ = SetWindowRgn(h, Some(rgn), true); // Windows giữ region, không xoá
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hotkey_parse_roundtrip() {
        let h = Hotkey::parse("Win+Shift+S").unwrap();
        assert_eq!(h.vk, 'S' as u32);
        assert!(h.win && h.shift && !h.ctrl && !h.alt);
        assert_eq!(h.display(), "Win+Shift+S");
        assert_eq!(h.tokens(), vec!["Win", "Shift", "S"]);
        assert_eq!(Hotkey::parse("ctrl+alt+f2").unwrap().display(), "Ctrl+Alt+F2");
        assert_eq!(Hotkey::parse("PrtSc").unwrap().vk, 0x2C);
        assert!(Hotkey::parse("Ctrl+").is_none());
        assert!(Hotkey::parse("A+B").is_none());
    }

    #[test]
    fn hotkey_validation() {
        assert!(valid_hotkey("Win+Shift+S").is_ok());
        assert!(valid_hotkey("Alt+Space").is_ok());
        assert!(valid_hotkey("F2").is_ok());
        assert!(valid_hotkey("PrtSc").is_ok());
        assert!(valid_hotkey("S").is_err(), "chữ đơn không được nuốt toàn máy");
        assert!(valid_hotkey("Escape").is_err());
    }

    #[test]
    fn spotlight_hotkey_default_is_valid_and_free() {
        let spot = HOTKEY_SLOTS.iter().find(|(s, _)| *s == "spot").expect("có slot spotlight").1;
        assert_eq!(spot, "Alt+Space");
        assert!(valid_hotkey(spot).is_ok());
        let h = Hotkey::parse(spot).expect("phân tích được Alt+Space");
        assert_eq!(h.vk, 0x20);
        assert!(h.alt && !h.ctrl && !h.shift && !h.win);
        assert_eq!(h.display(), "Alt+Space");
        assert_eq!(h.tokens(), vec!["Alt", "Space"]);
        assert!(h.matches(0x20, false, true, false, false));
        for (s, d) in HOTKEY_SLOTS {
            if s != "spot" && !d.is_empty() {
                assert_ne!(d, spot, "không trùng phím chụp/quay của S.ynk");
            }
        }
    }

    #[test]
    fn paste_requires_live_foreground_target() {
        assert!(can_send_paste(true, true));
        assert!(!can_send_paste(true, false), "mất foreground trước khi SendInput → không dán bừa");
        assert!(!can_send_paste(false, true));
        assert!(!can_send_paste(false, false));
        assert!(!valid_target(0));
        assert!(!is_foreground(0));
    }

    #[test]
    fn hook_matches_and_swallows_alt_space() {
        let spot = HOTKEY_SLOTS.iter().find(|(s, _)| *s == "spot").unwrap().1;
        let cfg = [("spotlight", Hotkey::parse(spot).unwrap())];
        // WM_SYSKEYDOWN của phím Space khi đang giữ Alt → khớp Spotlight (Alt nhả được mask bằng 0xE8)
        assert_eq!(hook_keydown_match(&cfg, 0x20, false, true, false, false), Some(("spotlight", false, true)));
        assert!(hook_keydown_match(&cfg, 0x20, false, false, false, false).is_none());
        swallow_following_keyup(0x20);
        assert!(should_swallow_keyup(0x20), "nuốt Space nhả");
        assert!(!should_swallow_keyup(0x20), "không nuốt lặp");
        assert!(!should_swallow_keyup(0xA4), "không nuốt Alt trái nhả (tránh kẹt Alt)");
        assert!(!should_swallow_keyup(0xA5), "không nuốt Alt phải nhả");
        assert!(!should_swallow_keyup(0x12), "không nuốt VK_MENU nhả");
    }
}
