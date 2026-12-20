//! Gỡ cài đặt ứng dụng từ menu Spotlight (chỉ đọc registry, không tự xoá file/khoá):
//! - Chỉ hiện với mục `HitKind::App` có đích là tệp `.exe`/`.lnk` hoặc `shell:AppsFolder\…`;
//!   ẩn với URI game (`steam://`, `com.epicgames…`), liên kết web, đích lạ.
//! - Đối chiếu mục trong registry Uninstall (HKLM/HKCU, 32/64-bit): có đích thật (giải `.lnk`)
//!   thì CHỈ khớp đường dẫn lệnh gỡ / thư mục cài / icon; không có đích (AppsFolder/AUMID) thì
//!   chỉ khớp tên hiển thị chính xác sau bỏ dấu (không prefix/substring → không gỡ nhầm Paint.NET).
//! - Chạy `UninstallString` (không thêm cờ im lặng) bằng `ShellExecuteW open`; không chờ, không chặn UI.
//! - Không tìm thấy → mở `ms-settings:appsfeatures` và báo người dùng gỡ tại đó.
//! Phần chọn/khớp/phân tích dòng lệnh là hàm thuần có test; test không đụng registry hay gỡ thật.

use std::path::Path;

use super::matcher;
use super::{has_uri_scheme, is_shell_target};

#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct UninstallEntry {
    pub display_name: String,
    pub install_location: String,
    pub display_icon: String,
    pub uninstall_string: String,
    pub quiet_uninstall_string: String,
    pub key_path: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedCommand {
    pub exe: String,
    pub args: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UninstallPlan {
    pub display_name: String,
    pub command: ParsedCommand,
}

/// Đích của mục App có thể gỡ không (`.lnk`/`.exe` đường dẫn thật hoặc `shell:AppsFolder\…`).
/// URI game, liên kết web và đích lạ bị ẩn.
pub fn is_uninstall_eligible(payload: &str) -> bool {
    let t = payload.trim().trim_matches('"');
    if t.is_empty() || has_uri_scheme(t) {
        return false;
    }
    let low = t.to_ascii_lowercase();
    if is_shell_target(t) {
        return low.starts_with("shell:appsfolder\\");
    }
    if low.starts_with("http://") || low.starts_with("https://") {
        return false;
    }
    let b = t.as_bytes();
    let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
    let unc = t.starts_with(r"\\");
    if !(drive || unc) {
        return false;
    }
    low.ends_with(".exe") || low.ends_with(".lnk") || low.contains(".exe\"")
}

fn norm_path(s: &str) -> String {
    let mut t = s.trim().trim_matches('"').replace('/', "\\");
    while t.len() > 3 && t.ends_with('\\') {
        t.pop();
    }
    t.to_lowercase()
}

/// Đường dẫn tệp từ giá trị `DisplayIcon` (vd `"C:\App\a.exe",0` → `c:\app\a.exe`).
pub fn display_icon_path(icon: &str) -> String {
    let t = icon.trim();
    let cut = if let Some(rest) = t.strip_prefix('"') {
        rest.find('"').map(|i| &rest[..i]).unwrap_or(rest)
    } else {
        t.split(',').next().unwrap_or("")
    };
    norm_path(cut)
}

fn parent_of(path_norm: &str) -> &str {
    match path_norm.rfind('\\') {
        Some(i) if i >= 3 => &path_norm[..i],
        _ => "",
    }
}

fn fold_norm(s: &str) -> String {
    let f: String = matcher::fold(s).into_iter().collect();
    f.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Điểm khớp một mục registry với ứng dụng — bảo thủ để không gỡ nhầm app:
/// - Có đích thật: CHỈ khớp đường dẫn (lệnh gỡ / thư mục cài / icon), không khớp tên mờ.
/// - Không có đích (AppsFolder/Store/AUMID): tên hiển thị phải bằng nhau sau khi bỏ dấu/hoa-thường/
///   khoảng trắng; không dùng prefix hay substring ("Paint" không được khớp "Paint.NET").
pub fn match_score(app_name: &str, target_path: &str, e: &UninstallEntry) -> Option<i32> {
    if e.uninstall_string.trim().is_empty() {
        return None;
    }
    let target = norm_path(target_path);
    let has_target = !target.is_empty() && !target.starts_with("shell:");
    if has_target {
        let mut best: Option<i32> = None;
        let mut upd = |s: i32| best = Some(best.map_or(s, |b| b.max(s)));
        let un = e.uninstall_string.to_lowercase().replace('/', "\\");
        let il = norm_path(&e.install_location);
        let icon = display_icon_path(&e.display_icon);
        let tparent = parent_of(&target);
        if un.contains(&target) {
            upd(6200);
        }
        if !icon.is_empty() && icon == target {
            upd(6000);
        }
        if !il.is_empty() && (il == target || il == tparent || target.starts_with(&format!("{il}\\"))) {
            upd(5000);
        }
        if !icon.is_empty() && (!tparent.is_empty() && icon == tparent || icon.starts_with(&format!("{}\\", target))) {
            upd(4000);
        }
        return best;
    }
    let an = fold_norm(app_name);
    let dn = fold_norm(&e.display_name);
    (!an.is_empty() && dn == an).then_some(3200)
}

/// Chọn mục registry tốt nhất (điểm cao nhất; hoà → tên ngắn hơn rồi key ổn định).
pub fn pick_uninstall<'a>(app_name: &str, target_path: &str, entries: &'a [UninstallEntry]) -> Option<&'a UninstallEntry> {
    let mut best: Option<(i32, &UninstallEntry)> = None;
    for e in entries {
        let Some(s) = match_score(app_name, target_path, e) else { continue };
        let better = match best {
            None => true,
            Some((bs, be)) => {
                s > bs
                    || (s == bs
                        && (e.display_name.chars().count(), e.display_name.to_lowercase(), &e.key_path)
                            < (be.display_name.chars().count(), be.display_name.to_lowercase(), &be.key_path))
            }
        };
        if better {
            best = Some((s, e));
        }
    }
    best.map(|(_, e)| e)
}

// ---------------------------------------------------------------- dòng lệnh

/// Tách dòng lệnh Windows thành chương trình + đối số (quy tắc dấu nháy kép / dấu gạch chéo ngược).
pub fn split_command_line(cmd: &str) -> Result<Vec<String>, String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    let mut in_quotes = false;
    let mut started = false;
    let chars: Vec<char> = cmd.chars().collect();
    let mut i = 0usize;
    while i < chars.len() {
        let c = chars[i];
        if c == '\\' {
            let mut n = 0usize;
            while i + n < chars.len() && chars[i + n] == '\\' {
                n += 1;
            }
            if i + n < chars.len() && chars[i + n] == '"' {
                for _ in 0..n / 2 {
                    cur.push('\\');
                }
                if n % 2 == 1 {
                    cur.push('"');
                } else {
                    in_quotes = !in_quotes;
                }
                started = true;
                i += n + 1;
            } else {
                for _ in 0..n {
                    cur.push('\\');
                }
                started = true;
                i += n;
            }
        } else if c == '"' {
            in_quotes = !in_quotes;
            started = true;
            i += 1;
        } else if c.is_whitespace() && !in_quotes {
            if started {
                out.push(std::mem::take(&mut cur));
                started = false;
            }
            i += 1;
        } else {
            cur.push(c);
            started = true;
            i += 1;
        }
    }
    if in_quotes {
        return Err("Dòng lệnh thiếu dấu nháy đóng".into());
    }
    if started {
        out.push(cur);
    }
    if out.is_empty() || out[0].is_empty() {
        return Err("Dòng lệnh rỗng".into());
    }
    Ok(out)
}

/// Trích một đối số để ghép lại dòng lệnh (quy tắc CRT: nháy kép khi có khoảng trắng, nhân đôi `\` trước `"`).
pub fn quote_arg(arg: &str) -> String {
    if !arg.is_empty() && !arg.chars().any(|c| c.is_whitespace() || c == '"') {
        return arg.to_string();
    }
    let mut out = String::from("\"");
    let mut bs = 0usize;
    for c in arg.chars() {
        match c {
            '\\' => bs += 1,
            '"' => {
                for _ in 0..bs * 2 + 1 {
                    out.push('\\');
                }
                out.push('"');
                bs = 0;
            }
            _ => {
                for _ in 0..bs {
                    out.push('\\');
                }
                bs = 0;
                out.push(c);
            }
        }
    }
    for _ in 0..bs * 2 {
        out.push('\\');
    }
    out.push('"');
    out
}

pub fn format_command_line(exe: &str, args: &[String]) -> String {
    let mut parts = vec![quote_arg(exe)];
    parts.extend(args.iter().map(|a| quote_arg(a)));
    parts.join(" ")
}

pub fn parse_command_line(cmd: &str) -> Result<ParsedCommand, String> {
    let mut toks = split_command_line(cmd)?;
    let exe = toks.remove(0);
    Ok(ParsedCommand { exe, args: toks })
}

pub fn is_msiexec(exe: &str) -> bool {
    let name = Path::new(exe.trim().trim_matches('"')).file_name().and_then(|s| s.to_str()).unwrap_or(exe).to_lowercase();
    name == "msiexec" || name == "msiexec.exe"
}

/// Kế hoạch gỡ thuần từ danh sách mục registry (dùng cho test và runtime).
/// Không tìm thấy / dòng lệnh hỏng → mở trang Ứng dụng trong Cài đặt Windows.
pub fn plan_uninstall(app_name: &str, target_path: &str, entries: &[UninstallEntry]) -> Option<UninstallPlan> {
    let e = pick_uninstall(app_name, target_path, entries)?;
    let cmd = parse_command_line(&e.uninstall_string).ok()?;
    Some(UninstallPlan { display_name: e.display_name.clone(), command: cmd })
}

// ---------------------------------------------------------------- đích thật + registry (runtime)

/// Giải lối tắt `.lnk` → đường dẫn đích thật qua COM `IShellLinkW`.
pub fn resolve_lnk_target(lnk: &str) -> Option<String> {
    use windows::core::{Interface, GUID, PCWSTR};
    use windows::Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, STGM_READ};
    use windows::Win32::Storage::FileSystem::WIN32_FIND_DATAW;
    use windows::Win32::UI::Shell::IShellLinkW;
    const CLSID_SHELL_LINK: GUID = GUID { data1: 0x00021401, data2: 0x0000, data3: 0x0000, data4: [0xC0, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x46] };
    let wide = crate::util::wide(lnk);
    unsafe {
        let co = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let inited = co.is_ok();
        let res = (|| -> Option<String> {
            let link: IShellLinkW = CoCreateInstance(&CLSID_SHELL_LINK, None, CLSCTX_INPROC_SERVER).ok()?;
            let pf: IPersistFile = link.cast().ok()?;
            pf.Load(PCWSTR(wide.as_ptr()), STGM_READ).ok()?;
            let mut buf = [0u16; 1024];
            let mut fd = WIN32_FIND_DATAW::default();
            link.GetPath(&mut buf, &mut fd, 0).ok()?;
            let n = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
            let s = String::from_utf16_lossy(&buf[..n]);
            (!s.trim().is_empty()).then_some(s)
        })();
        if inited {
            CoUninitialize();
        }
        res
    }
}

/// Đích thật để đối chiếu registry: `.lnk` giải qua COM, `.exe` giữ nguyên; `shell:AppsFolder\…`
/// nếu phần sau là đường dẫn `.exe`/`.lnk` thật thì lấy luôn, còn lại trả rỗng (đối chiếu theo tên).
pub fn resolve_target(payload: &str) -> String {
    let t = payload.trim().trim_matches('"');
    if is_shell_target(t) {
        let low = t.to_ascii_lowercase();
        const PREFIX: &str = r"shell:appsfolder\";
        if !low.starts_with(PREFIX) {
            return String::new();
        }
        let rest = t[PREFIX.len()..].trim().trim_matches('"');
        let rl = rest.to_ascii_lowercase();
        let b = rest.as_bytes();
        let drive = b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/');
        if (drive || rest.starts_with(r"\\")) && (rl.ends_with(".exe") || rl.ends_with(".lnk")) {
            return if rl.ends_with(".lnk") { resolve_lnk_target(rest).unwrap_or_else(|| rest.to_string()) } else { rest.to_string() };
        }
        return String::new();
    }
    if t.to_ascii_lowercase().ends_with(".lnk") {
        return resolve_lnk_target(t).unwrap_or_else(|| t.to_string());
    }
    t.to_string()
}

fn reg_str(root: windows::Win32::System::Registry::HKEY, sub: &str, name: &str, view: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<String> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW, KEY_READ, REG_EXPAND_SZ, REG_SZ, REG_VALUE_TYPE};
    let (wsub, wname) = (crate::util::wide(sub), crate::util::wide(name));
    let mut key = windows::Win32::System::Registry::HKEY::default();
    if unsafe { RegOpenKeyExW(root, PCWSTR(wsub.as_ptr()), Some(0), KEY_READ | view, &mut key) } != ERROR_SUCCESS {
        return None;
    }
    let mut got_ty = REG_VALUE_TYPE(0);
    let mut len = 0u32;
    let r = unsafe { RegQueryValueExW(key, PCWSTR(wname.as_ptr()), None, Some(&mut got_ty), None, Some(&mut len)) };
    let mut out = None;
    if r == ERROR_SUCCESS && len >= 2 && (got_ty == REG_SZ || got_ty == REG_EXPAND_SZ) {
        let mut buf = vec![0u8; len as usize];
        let r2 = unsafe { RegQueryValueExW(key, PCWSTR(wname.as_ptr()), None, Some(&mut got_ty), Some(buf.as_mut_ptr()), Some(&mut len)) };
        if r2 == ERROR_SUCCESS {
            buf.truncate(len as usize);
            let u: Vec<u16> = buf.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let mut s = crate::util::from_wide(&u).trim().to_string();
            if got_ty == REG_EXPAND_SZ {
                s = crate::startup::expand(&s);
            }
            if !s.is_empty() {
                out = Some(s);
            }
        }
    }
    unsafe {
        let _ = RegCloseKey(key);
    }
    out
}

fn reg_dword(root: windows::Win32::System::Registry::HKEY, sub: &str, name: &str, view: windows::Win32::System::Registry::REG_SAM_FLAGS) -> Option<u32> {
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegCloseKey, RegOpenKeyExW, RegQueryValueExW, KEY_READ, REG_DWORD, REG_VALUE_TYPE};
    let (wsub, wname) = (crate::util::wide(sub), crate::util::wide(name));
    let mut key = windows::Win32::System::Registry::HKEY::default();
    if unsafe { RegOpenKeyExW(root, PCWSTR(wsub.as_ptr()), Some(0), KEY_READ | view, &mut key) } != ERROR_SUCCESS {
        return None;
    }
    let mut ty = REG_VALUE_TYPE(0);
    let mut d = 0u32;
    let mut len = 4u32;
    let r = unsafe { RegQueryValueExW(key, PCWSTR(wname.as_ptr()), None, Some(&mut ty), Some(&mut d as *mut u32 as *mut u8), Some(&mut len)) };
    unsafe {
        let _ = RegCloseKey(key);
    }
    (r == ERROR_SUCCESS && ty == REG_DWORD).then_some(d)
}

/// Liệt kê mục Uninstall trong registry (HKLM/HKCU × 64/32-bit). Bỏ mục hệ thống/cha/không có lệnh gỡ.
pub fn scan_uninstall_entries() -> Vec<UninstallEntry> {
    use windows::core::PWSTR;
    use windows::Win32::Foundation::ERROR_SUCCESS;
    use windows::Win32::System::Registry::{RegCloseKey, RegEnumKeyExW, RegOpenKeyExW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
    const NORMAL: &str = r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall";
    let mut out: Vec<UninstallEntry> = Vec::new();
    let mut seen: std::collections::HashSet<String> = std::collections::HashSet::new();
    let combos: [(HKEY, &str, windows::Win32::System::Registry::REG_SAM_FLAGS); 4] = [
        (HKEY_LOCAL_MACHINE, NORMAL, KEY_WOW64_64KEY),
        (HKEY_LOCAL_MACHINE, NORMAL, KEY_WOW64_32KEY),
        (HKEY_CURRENT_USER, NORMAL, KEY_WOW64_64KEY),
        (HKEY_CURRENT_USER, NORMAL, KEY_WOW64_32KEY),
    ];
    for (root, base, view) in combos {
        let wbase = crate::util::wide(base);
        let mut key = HKEY::default();
        if unsafe { RegOpenKeyExW(root, windows::core::PCWSTR(wbase.as_ptr()), Some(0), KEY_READ | view, &mut key) } != ERROR_SUCCESS {
            continue;
        }
        for i in 0..1500u32 {
            let mut namebuf = [0u16; 512];
            let mut len = namebuf.len() as u32;
            let r = unsafe { RegEnumKeyExW(key, i, Some(PWSTR(namebuf.as_mut_ptr())), &mut len, None, None, None, None) };
            if r != ERROR_SUCCESS {
                break;
            }
            let subname = String::from_utf16_lossy(&namebuf[..len as usize]);
            let sub = format!(r"{base}\{subname}");
            if !seen.insert(format!("{}|{}", if view == KEY_WOW64_32KEY { "32" } else { "64" }, sub.to_lowercase())) {
                continue;
            }
            if reg_dword(root, &sub, "SystemComponent", view) == Some(1) {
                continue;
            }
            if reg_str(root, &sub, "ParentKeyName", view).is_some() {
                continue;
            }
            let Some(display_name) = reg_str(root, &sub, "DisplayName", view) else { continue };
            let Some(uninstall_string) = reg_str(root, &sub, "UninstallString", view) else { continue };
            let e = UninstallEntry {
                display_name,
                install_location: reg_str(root, &sub, "InstallLocation", view).unwrap_or_default(),
                display_icon: reg_str(root, &sub, "DisplayIcon", view).unwrap_or_default(),
                uninstall_string,
                quiet_uninstall_string: reg_str(root, &sub, "QuietUninstallString", view).unwrap_or_default(),
                key_path: sub,
            };
            out.push(e);
            if out.len() >= 1500 {
                break;
            }
        }
        unsafe {
            let _ = RegCloseKey(key);
        }
    }
    out
}

/// Nếu `exe` (chưa đặt nháy) chứa khoảng trắng thì thử gộp các đối số đầu vào cho tới khi thành tệp có thật.
fn repair_exe_path(cmd: &mut ParsedCommand) {
    if Path::new(&cmd.exe).is_file() {
        return;
    }
    let mut candidate = cmd.exe.clone();
    let mut consumed = 0usize;
    for a in &cmd.args {
        candidate.push(' ');
        candidate.push_str(a);
        consumed += 1;
        if Path::new(&candidate).is_file() {
            cmd.exe = candidate;
            cmd.args.drain(..consumed);
            return;
        }
    }
}

/// Chạy lệnh gỡ bằng ShellExecuteW `open` (không chờ, không thêm cờ im lặng).
pub fn shell_exec_uninstall(plan: &UninstallPlan) -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let mut cmd = plan.command.clone();
    repair_exe_path(&mut cmd);
    let args = cmd.args.iter().map(|a| quote_arg(a)).collect::<Vec<_>>().join(" ");
    let w = |s: &str| crate::util::wide(s);
    let (op, f, p) = (w("open"), w(&cmd.exe), w(&args));
    let r = unsafe {
        ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(f.as_ptr()),
            if args.is_empty() { PCWSTR::null() } else { PCWSTR(p.as_ptr()) },
            PCWSTR::null(),
            SW_SHOWNORMAL,
        )
    };
    if (r.0 as isize) <= 32 {
        return Err(format!("Không chạy được trình gỡ {}: mã {}", cmd.exe, r.0 as isize));
    }
    Ok(())
}

/// Mở trang Ứng dụng đã cài trong Cài đặt Windows.
pub fn open_apps_settings() -> Result<(), String> {
    use windows::core::PCWSTR;
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let w = |s: &str| crate::util::wide(s);
    let (op, f) = (w("open"), w("ms-settings:appsfeatures"));
    let r = unsafe { ShellExecuteW(None, PCWSTR(op.as_ptr()), PCWSTR(f.as_ptr()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
    if (r.0 as isize) <= 32 {
        return Err("Không mở được Cài đặt › Ứng dụng".into());
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UninstallOutcome {
    Launched(String),
    OpenedSettings,
}

/// Gỡ ứng dụng: giải đích thật, đối chiếu registry, chạy `UninstallString`; không khớp → mở Cài đặt.
/// Chạy ở luồng nền (registry + COM); không xoá file/khoá trực tiếp.
pub fn uninstall_app(app_name: &str, payload: &str) -> Result<UninstallOutcome, String> {
    let target = resolve_target(payload);
    let entries = scan_uninstall_entries();
    if let Some(plan) = plan_uninstall(app_name, &target, &entries) {
        shell_exec_uninstall(&plan)?;
        return Ok(UninstallOutcome::Launched(plan.display_name));
    }
    open_apps_settings()?;
    Ok(UninstallOutcome::OpenedSettings)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(name: &str, install: &str, icon: &str, uninstall: &str) -> UninstallEntry {
        UninstallEntry {
            display_name: name.into(),
            install_location: install.into(),
            display_icon: icon.into(),
            uninstall_string: uninstall.into(),
            quiet_uninstall_string: String::new(),
            key_path: format!(r"HKCU\...\{name}"),
        }
    }

    #[test]
    fn resolve_target_extracts_exe_from_appsfolder_but_ignores_aumid_and_uri() {
        assert_eq!(resolve_target(r"shell:AppsFolder\D:\Apps\Tool\tool.exe"), r"D:\Apps\Tool\tool.exe");
        assert_eq!(resolve_target(r"shell:AppsFolder\Microsoft.WindowsCalculator_8wekyb3d8bbwe!App"), "");
        assert_eq!(resolve_target("steam://rungameid/570"), "steam://rungameid/570");
        assert_eq!(resolve_target(r"C:\Apps\Thing\thing.exe"), r"C:\Apps\Thing\thing.exe");
    }

    #[test]
    fn eligibility_hides_uris_and_allows_exe_lnk_appsfolder() {
        assert!(is_uninstall_eligible(r"C:\Start\Notepad++.lnk"));
        assert!(is_uninstall_eligible(r"C:\Program Files\App\app.exe"));
        assert!(is_uninstall_eligible(r"shell:AppsFolder\Claude_x!Claude"));
        assert!(is_uninstall_eligible(r"SHELL:AppsFolder\Chrome"));
        assert!(!is_uninstall_eligible("steam://rungameid/570"));
        assert!(!is_uninstall_eligible("com.epicgames.launcher://apps/Fortnite"));
        assert!(!is_uninstall_eligible("https://example.com"));
        assert!(!is_uninstall_eligible("ms-settings:appsfeatures"));
        assert!(!is_uninstall_eligible("shell:AppsFolder"));
        assert!(!is_uninstall_eligible("notepad.exe"));
        assert!(!is_uninstall_eligible(""));
    }

    #[test]
    fn matching_prefers_target_then_location_then_name() {
        let target = r"C:\Program Files\Example\example.exe";
        let by_target = entry("Example Studio", "", r"C:\Program Files\Example\example.exe,0", "\"C:\\Program Files\\Example\\unins.exe\" /SILENT");
        let by_loc = entry("Example Studio", r"C:\Program Files\Example", "", r"C:\Program Files\Example\unins.exe");
        let by_name = entry("Example Studio", r"D:\Other", "", r"D:\Other\unins.exe");
        let unrelated = entry("Khác hẳn", r"C:\Foo", "", r"C:\Foo\unins.exe");
        let entries = vec![unrelated.clone(), by_name.clone(), by_loc.clone(), by_target.clone()];
        let pick = pick_uninstall("Example Studio", target, &entries).unwrap();
        assert_eq!(pick.uninstall_string, by_target.uninstall_string, "khớp đích thật thắng khớp tên");
        assert!(match_score("Example Studio", target, &by_target).unwrap() > match_score("Example Studio", target, &by_loc).unwrap());
        // có đích thật thì KHÔNG fallback theo tên: entry chỉ trùng tên mà sai đường dẫn bị bỏ
        assert!(match_score("Example Studio", target, &by_name).is_none());
        // không có đích (AppsFolder) → chỉ khớp tên CHÍNH XÁC sau chuẩn hoá
        let pick = pick_uninstall("example studio", "", &entries).unwrap();
        assert_eq!(pick.uninstall_string, by_name.uninstall_string);
        // "Paint" không được khớp nhầm "Paint.NET" (prefix/substring), kể cả khi không có đích
        let paint_net = entry("Paint.NET", r"D:\PaintNet", "", r"D:\PaintNet\unins.exe");
        assert!(pick_uninstall("Paint", "", &[paint_net.clone()]).is_none(), "prefix tên không được gỡ nhầm");
        assert!(pick_uninstall("Paint", r"C:\MyPaint\paint.exe", &[paint_net.clone()]).is_none());
        assert!(pick_uninstall("Paint.NET", "", &[paint_net.clone()]).is_some());
        assert_eq!(pick_uninstall("  paint.net  ", "", &[paint_net]).unwrap().display_name, "Paint.NET");
        // đích thật đúng nhưng tên khác hẳn vẫn khớp; entry trùng tên đúng mà đường dẫn khác thì không
        let only_name = entry("Example Studio", r"D:\Other", "", r"D:\Other\unins.exe");
        assert!(pick_uninstall("Example Studio", target, &[only_name]).is_none());
        // bỏ dấu, hoa thường
        let ve = entry("Ứng dụng Mẫu", "", "", r"C:\Mau\unins.exe");
        assert!(pick_uninstall("ung dung mau", "", &[unrelated.clone(), ve]).is_some());
        // không khớp / thiếu lệnh gỡ
        assert!(pick_uninstall("Không Tồn Tại", r"C:\Other\unknown.exe", &entries).is_none());
        // khớp theo đích thật dù tên hiển thị khác tên app
        assert!(pick_uninstall("Tên Khác", target, &entries).is_some());
        let no_cmd = entry("Example Studio", r"C:\Program Files\Example", "", "   ");
        assert!(pick_uninstall("Example Studio", target, &[no_cmd]).is_none());
    }

    #[test]
    fn command_line_parse_quote_and_msiexec() {
        let p = parse_command_line(r#""C:\Program Files\App\unins000.exe" /SILENT /LOG"out.log""#).unwrap();
        assert_eq!(p.exe, r"C:\Program Files\App\unins000.exe");
        assert_eq!(p.args, vec!["/SILENT", "/LOGout.log"]);
        let p = parse_command_line(r"MsiExec.exe /I{1234-ABCD}").unwrap();
        assert_eq!(p.exe, "MsiExec.exe");
        assert!(is_msiexec(&p.exe));
        assert_eq!(p.args, vec!["/I{1234-ABCD}"]);
        assert!(is_msiexec(r"C:\Windows\System32\msiexec.exe"));
        assert!(!is_msiexec(r"C:\App\notmsiexec.exe"));
        // đường dẫn có khoảng trắng không đặt nháy → tách theo khoảng trắng (runtime sẽ gộp lại nếu tệp có thật)
        let p = parse_command_line(r"C:\Program Files\App\unins.exe /X").unwrap();
        assert_eq!(p.exe, r"C:\Program");
        // nháy lồng / gạch chéo
        assert_eq!(split_command_line(r#"a "b c" d"e f"g"#).unwrap(), vec!["a", "b c", "de fg"]);
        assert_eq!(split_command_line(r#"a "b\"c" d"#).unwrap(), vec!["a", "b\"c", "d"]);
        assert!(split_command_line("").is_err());
        assert!(split_command_line(r#""abc"#).is_err());
        // ghép lại rồi tách giữ nguyên đối số có khoảng trắng/nháy
        let args = vec!["/X".to_string(), "a b".to_string(), "say \"hi\"".to_string()];
        let line = format_command_line(r"C:\Program Files\A.exe", &args);
        let back = parse_command_line(&line).unwrap();
        assert_eq!(back.exe, r"C:\Program Files\A.exe");
        assert_eq!(back.args, args);
        assert_eq!(quote_arg("plain"), "plain");
        assert_eq!(quote_arg("a b"), "\"a b\"");
        assert_eq!(quote_arg(""), "\"\"");
    }

    #[test]
    fn plan_uninstall_launches_only_uninstall_string_without_silent_flags() {
        let e = entry("App", r"C:\App", "", r#""C:\App\uninst.exe" /interactive"#);
        let plan = plan_uninstall("App", r"C:\App\app.exe", &[e]).expect("phải có kế hoạch");
        assert_eq!(plan.command.exe, r"C:\App\uninst.exe");
        assert_eq!(plan.command.args, vec!["/interactive"]);
        assert!(!plan.command.args.iter().any(|a| a.eq_ignore_ascii_case("/S") || a.eq_ignore_ascii_case("/SILENT")), "không tự thêm cờ im lặng");
        // lệnh hỏng → không có kế hoạch (rơi xuống mở Cài đặt)
        let bad = entry("App", r"C:\App", "", r#""C:\App\uninst.exe /X"#);
        assert!(plan_uninstall("App", r"C:\App\app.exe", &[bad]).is_none());
        // không khớp → mở Cài đặt (None)
        assert!(plan_uninstall("Khác", r"C:\Other\a.exe", &[entry("App", "", "", "uninst.exe")]).is_none());
    }

    #[test]
    fn display_icon_path_handles_quotes_and_index() {
        assert_eq!(display_icon_path(r#""C:\Program Files\A\a.exe",0"#), r"c:\program files\a\a.exe");
        assert_eq!(display_icon_path(r"C:\App\a.exe,0"), r"c:\app\a.exe");
        assert_eq!(display_icon_path(r"C:\App\a.exe"), r"c:\app\a.exe");
        assert_eq!(display_icon_path(""), "");
    }
}
