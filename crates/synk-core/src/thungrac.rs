//! Đưa một mục vào Thùng rác một cách chắc chắn: hoặc vào Thùng rác (lấy lại được), hoặc không đụng gì.
//! Không có đường lùi nào sang xoá hẳn. Thùng rác tắt, hết chỗ, mục đã đổi, nơi hệ thống… đều bị từ chối.

use crate::dungluong::{self, Ctl, CLOUD, ROOT};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex};
use windows::core::{implement, Ref, HRESULT, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, E_ABORT, HANDLE, HWND, LPARAM, WPARAM};
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::Input::KeyboardAndMouse::EnableWindow;
use windows::Win32::UI::Shell::*;
use windows::Win32::UI::WindowsAndMessaging::{EnumThreadWindows, IsWindowVisible, PostMessageW, WM_CLOSE};

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn low(p: &str) -> String {
    p.trim_end_matches('\\').to_lowercase()
}
/// `p` là `top` hoặc nằm trong `top` (so theo từng cấp, không phân biệt hoa thường).
fn inside(p: &str, top: &str) -> bool {
    let (p, top) = (low(p), low(top));
    !top.is_empty() && (p == top || p.strip_prefix(&top).is_some_and(|r| r.starts_with('\\')))
}

/* ---- nơi được bảo vệ ---- */

#[derive(Default)]
struct Safe {
    /// cả cây: hệ thống, chương trình, S.ynk
    trees: Vec<String>,
    /// chỉ chính thư mục đó (và mọi thư mục chứa nó): Desktop, Tài liệu, AppData…
    homes: Vec<String>,
    /// nơi chứa hồ sơ mọi tài khoản: mục nằm ngay trong đó là hồ sơ của một người
    users: Vec<String>,
}

fn known(id: &windows::core::GUID) -> Option<String> {
    unsafe {
        let p = SHGetKnownFolderPath(id, KF_FLAG_DONT_VERIFY, None).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s.filter(|s| !s.is_empty())
    }
}

fn safe() -> Safe {
    let mut s = Safe::default();
    s.trees.extend([FOLDERID_Windows, FOLDERID_ProgramFiles, FOLDERID_ProgramFilesX86, FOLDERID_ProgramFilesX64, FOLDERID_ProgramData].iter().filter_map(known));
    let env = |k: &str| std::env::var(k).ok().filter(|v| !v.is_empty());
    s.trees.extend(["SystemRoot", "ProgramFiles", "ProgramFiles(x86)", "ProgramW6432", "ProgramData"].into_iter().filter_map(env));
    if let Some(d) = std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.to_string_lossy().into_owned())) {
        // chạy thẳng từ thư mục tải về: chỉ giữ chính thư mục đó và app, không khoá cả cây
        s.homes.push(format!("{d}\\S.ynk.exe"));
        if Path::new(&d).join("unins000.exe").exists() {
            s.trees.push(d.clone()); // bản cài ở chỗ tự chọn
        }
        s.homes.push(d);
    }
    for k in ["LOCALAPPDATA", "APPDATA"] {
        if let Some(d) = env(k) {
            s.trees.extend(["S.ynk", "S.ynk-rs", "Programs\\S.ynk"].map(|x| format!("{d}\\{x}")));
            s.homes.push(d);
        }
    }
    s.homes.extend(
        [
            FOLDERID_UserProfiles,
            FOLDERID_Profile,
            FOLDERID_Public,
            FOLDERID_Desktop,
            FOLDERID_Documents,
            FOLDERID_Downloads,
            FOLDERID_Pictures,
            FOLDERID_Videos,
            FOLDERID_Music,
            FOLDERID_RoamingAppData,
            FOLDERID_LocalAppData,
            FOLDERID_LocalAppDataLow,
            FOLDERID_SkyDrive,
            FOLDERID_StartMenu,
            FOLDERID_Startup,
            FOLDERID_Fonts,
            FOLDERID_Favorites,
            FOLDERID_SavedGames,
            FOLDERID_UserProgramFiles,
        ]
        .iter()
        .filter_map(known),
    );
    s.homes.extend(["USERPROFILE", "PUBLIC", "OneDrive", "OneDriveConsumer", "OneDriveCommercial"].into_iter().filter_map(env));
    // AppData có thể đã dời sang chỗ khác (máy công ty)
    s.trees.extend([FOLDERID_RoamingAppData, FOLDERID_LocalAppData].iter().filter_map(known).map(|d| format!("{d}\\Microsoft\\Windows")));
    s.users.extend(known(&FOLDERID_UserProfiles));
    if let Some(u) = env("USERPROFILE") {
        s.homes.push(format!("{u}\\AppData"));
        // registry của tài khoản, menu Start, dữ liệu của chính Windows; và gốc dữ liệu của mọi app Store
        s.trees.extend(["Local\\Microsoft\\Windows", "Roaming\\Microsoft\\Windows"].map(|x| format!("{u}\\AppData\\{x}")));
        s.homes.push(format!("{u}\\AppData\\Local\\Packages"));
    }
    s
}

/// Lý do không được đụng tới mục này; None = được.
fn refuse(p: &str, s: &Safe) -> Option<&'static str> {
    let b = p.as_bytes();
    if b.len() < 4 || !b[0].is_ascii_alphabetic() || &b[1..3] != b":\\" {
        return Some(if b.len() == 3 || b.len() == 2 { "Không xoá được cả ổ" } else { "Chỉ xoá được mục trên ổ gắn trong máy" });
    }
    let parts: Vec<&str> = p[3..].split('\\').collect();
    // Thùng rác của Windows không nhận đường dẫn dài
    if p.encode_utf16().count() > 259 {
        return Some("Đường dẫn dài quá 259 ký tự, Windows không đưa vào Thùng rác được. Hãy chọn thư mục ở phía trên");
    }
    if parts.iter().any(|x| x.is_empty() || matches!(*x, "." | "..") || x.ends_with(['.', ' ']) || x.contains(['/', ':', '*', '?', '"', '<', '>', '|', char::REPLACEMENT_CHARACTER])) {
        return Some("Tên mục này Windows không xử lý an toàn được");
    }
    const TOP: [&str; 13] = [
        "$recycle.bin",
        "system volume information",
        "recovery",
        "boot",
        "efi",
        "$winreagent",
        "$windows.~bt",
        "$windows.~ws",
        "config.msi",
        "windows",
        "program files",
        "program files (x86)",
        "programdata",
    ];
    const FILES: [&str; 7] = ["pagefile.sys", "hiberfil.sys", "swapfile.sys", "bootmgr", "bootnxt", "dumpstack.log", "dumpstack.log.tmp"];
    let first = parts[0].to_lowercase();
    if parts.iter().any(|x| x.eq_ignore_ascii_case("$recycle.bin")) || TOP.contains(&first.as_str()) || (parts.len() == 1 && FILES.contains(&first.as_str())) || s.trees.iter().any(|t| inside(p, t)) {
        return Some("Đây là nơi của Windows, chương trình hoặc S.ynk nên không xoá ở đây");
    }
    let (up, name) = p.rsplit_once('\\').unwrap_or(("", p));
    // ntuser.dat và các file đi kèm: registry của một tài khoản
    let hive = name.to_lowercase().starts_with("ntuser.");
    if hive && s.users.iter().any(|u| up.rsplit_once('\\').is_some_and(|x| low(x.0) == low(u))) {
        return Some("Đây là file cài đặt Windows của tài khoản nên không xoá ở đây");
    }
    if s.users.iter().any(|u| low(u) == low(up)) || s.trees.iter().chain(&s.homes).any(|t| inside(t, p)) {
        return Some("Thư mục này Windows hoặc tài khoản của bạn đang cần; hãy chọn mục bên trong");
    }
    None
}

/// Trong Thùng rác thật ở gốc ổ, không phải một thư mục trùng tên nằm sâu bên trong (bản sao lưu cả ổ).
fn in_bin(p: &str) -> bool {
    p.get(1..).is_some_and(|r| r.to_lowercase().starts_with(r":\$recycle.bin\"))
}

/* ---- nhận dạng mục ---- */

struct Open(HANDLE);
impl Drop for Open {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Id {
    volume: u32,
    /// 0 = hệ file không có số cố định (exFAT, FAT)
    file: u64,
    dir: bool,
    len: u64,
    born: u64,
    /// thư mục: bỏ qua (app khác ghi bên trong là đổi)
    wrote: u64,
}

/// Đường dẫn hiện tại của mục đang giữ tay nắm.
fn real_path(h: &Open) -> Option<String> {
    let mut buf = vec![0u16; 33_000];
    let n = unsafe { GetFinalPathNameByHandleW(h.0, &mut buf, FILE_NAME_NORMALIZED) } as usize;
    let s = String::from_utf16_lossy(buf.get(..n).filter(|b| !b.is_empty())?);
    Some(s.strip_prefix(r"\\?\").unwrap_or(&s).to_string())
}

const GONE: &str = "Mục đã thay đổi hoặc không còn, hãy quét lại";

/// Mở (chỉ đọc thuộc tính, không theo liên kết) và lấy nhận dạng. Đường dẫn thật phải đúng là `p`.
fn identify(p: &str) -> Result<(Open, Id), String> {
    unsafe {
        let w = wide(&format!(r"\\?\{p}"));
        let h = CreateFileW(
            PCWSTR(w.as_ptr()),
            FILE_READ_ATTRIBUTES.0,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            None,
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT,
            None,
        )
        .map_err(|_| GONE.to_string())?;
        let h = Open(h);
        let mut i = BY_HANDLE_FILE_INFORMATION::default();
        GetFileInformationByHandle(h.0, &mut i).map_err(|_| GONE.to_string())?;
        let a = i.dwFileAttributes;
        if a & FILE_ATTRIBUTE_REPARSE_POINT.0 != 0 {
            return Err("Mục này là liên kết hoặc file trên mây nên không xoá ở đây".into());
        }
        if a & (FILE_ATTRIBUTE_OFFLINE.0 | FILE_ATTRIBUTE_RECALL_ON_OPEN.0 | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS.0) != 0 {
            return Err("Mục này chỉ có trên mây, không chiếm chỗ trên ổ".into());
        }
        if a & FILE_ATTRIBUTE_SYSTEM.0 != 0 && !p[3..].contains('\\') {
            return Err("Đây là file hệ thống ở gốc ổ".into());
        }
        // thư mục cha bị tráo thành liên kết thì đường dẫn thật khác đường dẫn đang thấy
        if real_path(&h).is_none_or(|r| low(&r) != low(p)) {
            return Err("Đường dẫn này trỏ sang nơi khác (ổ ảo hoặc liên kết) nên không xoá ở đây".into());
        }
        let mut fs = [0u16; 32];
        let ntfs = GetVolumeInformationByHandleW(h.0, None, None, None, None, Some(&mut fs)).is_ok() && String::from_utf16_lossy(&fs).trim_end_matches('\0') == "NTFS";
        let t = |f: windows::Win32::Foundation::FILETIME| (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64;
        let dir = a & FILE_ATTRIBUTE_DIRECTORY.0 != 0;
        let id = Id {
            volume: i.dwVolumeSerialNumber,
            file: if ntfs { (i.nFileIndexHigh as u64) << 32 | i.nFileIndexLow as u64 } else { 0 },
            dir,
            len: if dir { 0 } else { (i.nFileSizeHigh as u64) << 32 | i.nFileSizeLow as u64 },
            born: t(i.ftCreationTime),
            wrote: if dir { 0 } else { t(i.ftLastWriteTime) },
        };
        Ok((h, id))
    }
}

/* ---- Thùng rác của ổ ---- */

fn reg(hive: windows::Win32::System::Registry::HKEY, key: &str, name: &str) -> Option<u32> {
    use windows::Win32::System::Registry::{RegGetValueW, RRF_RT_REG_DWORD};
    let (k, v) = (wide(key), wide(name));
    let (mut d, mut n) = (0u32, 4u32);
    unsafe { RegGetValueW(hive, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), RRF_RT_REG_DWORD, None, Some(&mut d as *mut _ as _), Some(&mut n)) }.is_ok().then_some(d)
}

/// Luật thuần: Thùng rác có nhận mục cỡ `size` mà không phải bỏ mục cũ nào không.
fn fits(size: u64, used: u64, cap_mb: Option<u32>) -> Result<(), String> {
    let Some(cap) = cap_mb.map(|m| (m as u64) << 20) else {
        // không rõ sức chứa: chỉ an toàn khi không có mục cũ nào để bị đẩy ra
        return if used == 0 { Ok(()) } else { Err("Không đọc được sức chứa Thùng rác của ổ này. Hãy xem và dọn Thùng rác trước".into()) };
    };
    if size > cap {
        return Err("Mục này lớn hơn sức chứa của Thùng rác, Windows sẽ xoá hẳn nên S.ynk dừng lại".into());
    }
    // đầy thì Windows tự xoá hẳn những mục cũ nhất trong đó
    if used.saturating_add(size) > cap {
        return Err("Thùng rác gần đầy, đưa thêm vào sẽ đẩy mục cũ ra mất hẳn. Hãy xem và dọn Thùng rác trước".into());
    }
    Ok(())
}

fn bin_ready(letter: char, volume: u32, size: u64) -> Result<(), String> {
    use windows::Win32::System::Registry::{HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE};
    const OFF: &str = "Thùng rác của ổ này đang tắt, xoá là mất hẳn nên S.ynk dừng lại";
    const POL: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
    const BIN: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket";
    if [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().any(|h| reg(h, POL, "NoRecycleFiles").unwrap_or(0) != 0) {
        return Err(OFF.into());
    }
    if reg(HKEY_CURRENT_USER, BIN, "UseGlobalSettings") == Some(1) && reg(HKEY_CURRENT_USER, BIN, "NukeOnDelete").unwrap_or(0) != 0 {
        return Err(OFF.into());
    }
    let root = wide(&format!("{letter}:\\"));
    const DRIVE_FIXED: u32 = 3;
    // USB, thẻ nhớ, ổ mạng thường không có Thùng rác
    if unsafe { GetDriveTypeW(PCWSTR(root.as_ptr())) } != DRIVE_FIXED {
        return Err("Ổ rời này không có Thùng rác, xoá là mất hẳn nên S.ynk không xoá ở đây".into());
    }
    // ổ khác gắn vào một thư mục thì có Thùng rác riêng, không phải của chữ ổ này
    let mut sn = 0u32;
    if unsafe { GetVolumeInformationW(PCWSTR(root.as_ptr()), None, Some(&mut sn), None, None, None) }.is_err() || sn != volume {
        return Err("Mục này nằm trên ổ khác gắn vào thư mục nên không xoá ở đây".into());
    }
    let mut vol = [0u16; 64];
    unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(root.as_ptr()), &mut vol) }.map_err(|_| "Không đọc được thông tin ổ".to_string())?;
    let vol = String::from_utf16_lossy(&vol);
    let guid = vol.split_once('{').and_then(|(_, r)| r.split_once('}')).map(|(g, _)| format!("{BIN}\\Volume\\{{{g}}}")).unwrap_or_default();
    if reg(HKEY_CURRENT_USER, &guid, "NukeOnDelete").unwrap_or(0) != 0 {
        return Err(OFF.into());
    }
    let mut q = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
    unsafe { SHQueryRecycleBinW(PCWSTR(root.as_ptr()), &mut q) }.map_err(|_| "Ổ này không dùng được Thùng rác".to_string())?;
    let used = { q.i64Size }.max(0) as u64;
    // quản trị viên đặt cỡ Thùng rác bằng chính sách thì số trong BitBucket không còn đúng
    let ruled = [HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE].into_iter().any(|h| reg(h, POL, "RecycleBinSize").is_some());
    fits(size, used, reg(HKEY_CURRENT_USER, &guid, "MaxCapacity").filter(|_| !ruled))
}

/* ---- hai bước: chuẩn bị (đo lại, hỏi người dùng) rồi chuyển ---- */

/// Mục đã kiểm tra, chờ người dùng xác nhận. Số liệu đo mới, không lấy từ lượt quét cũ.
#[derive(Clone, Debug)]
pub struct Ticket {
    pub path: String,
    pub dir: bool,
    pub bytes: u64,
    pub files: u32,
    /// nằm trong OneDrive: xoá ở đây là xoá trên mọi máy
    pub cloud: bool,
    id: Id,
}

/// Thư mục chứa thứ mà Thùng rác không giữ lại đủ thì không nhận.
fn whole(skipped: bool, cloud: bool, capped: bool) -> Result<(), String> {
    if skipped {
        return Err("Trong thư mục có chỗ Windows không cho đọc nên S.ynk không xoá".into());
    }
    if cloud {
        return Err("Trong thư mục có file chỉ nằm trên mây, vào Thùng rác chưa chắc lấy lại được nên S.ynk không xoá".into());
    }
    if capped {
        return Err("Thư mục có quá nhiều file để kiểm tra hết, hãy chọn từng thư mục bên trong".into());
    }
    Ok(())
}

/// (byte, số file) đo ngay lúc này.
fn weigh(path: &str, id: &Id, ctl: &Ctl) -> Result<(u64, u32), String> {
    if !id.dir {
        return Ok((id.len, 1));
    }
    let t = dungluong::measure(Path::new(path), ctl).map_err(|e| match e {
        dungluong::ScanErr::Root(e) => format!("Không đọc được thư mục: {e}"),
        dungluong::ScanErr::Stopped => "Đã dừng, chưa xoá gì".to_string(),
    })?;
    whole(ctl.skipped.load(Relaxed) > 0, t.any(CLOUD), t.capped)?;
    Ok((t.bytes(ROOT), t.files(ROOT)))
}

/// Kiểm tra và đo mục. Chưa đổi gì trên ổ. Có thể lâu với thư mục lớn: gọi ở luồng nền.
pub fn prepare(path: &str, ctl: Arc<Ctl>) -> Result<Ticket, String> {
    if let Some(why) = refuse(path, &safe()) {
        return Err(why.into());
    }
    let letter = path.chars().next().unwrap_or(' ');
    let _busy = dungluong::use_drive(letter, ctl.clone()).ok_or("Ổ đang được tháo")?;
    let (_h, id) = identify(path)?;
    let (bytes, files) = weigh(path, &id, &ctl)?;
    bin_ready(letter, id.volume, bytes)?;
    let cloud = ["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(|k| std::env::var(k).ok()).any(|d| inside(path, &d));
    Ok(Ticket { path: path.into(), dir: id.dir, bytes, files, cloud, id })
}

#[derive(Default, Debug)]
struct Seen {
    /// Windows định xoá hẳn: đã chặn
    nuke: bool,
    done: u32,
    bad: u32,
}

#[implement(IFileOperationProgressSink)]
struct Sink(Arc<Mutex<Seen>>);

#[allow(non_snake_case)]
impl IFileOperationProgressSink_Impl for Sink_Impl {
    fn PreDeleteItem(&self, flags: u32, _: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        if flags & TSF_DELETE_RECYCLE_IF_POSSIBLE.0 as u32 == 0 {
            self.0.lock().unwrap().nuke = true;
            return Err(E_ABORT.into());
        }
        Ok(())
    }
    fn PostDeleteItem(&self, _: u32, _: Ref<'_, IShellItem>, hr: HRESULT, new: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        // mục mới phải thật sự nằm trong Thùng rác
        let binned = new.ok().ok().and_then(shell_path).is_some_and(|p| in_bin(&p));
        let mut s = self.0.lock().unwrap();
        if hr.is_ok() && binned {
            s.done += 1;
        } else {
            s.bad += 1;
        }
        Ok(())
    }
    fn StartOperations(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn FinishOperations(&self, _: HRESULT) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreRenameItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostRenameItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreMoveItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostMoveItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreCopyItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostCopyItem(&self, _: u32, _: Ref<'_, IShellItem>, _: Ref<'_, IShellItem>, _: &PCWSTR, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        Ok(())
    }
    fn PreNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR) -> windows::core::Result<()> {
        Ok(())
    }
    fn PostNewItem(&self, _: u32, _: Ref<'_, IShellItem>, _: &PCWSTR, _: &PCWSTR, _: u32, _: HRESULT, _: Ref<'_, IShellItem>) -> windows::core::Result<()> {
        Ok(())
    }
    fn UpdateProgress(&self, _: u32, _: u32) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResetTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn PauseTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
    fn ResumeTimer(&self) -> windows::core::Result<()> {
        Ok(())
    }
}

fn shell_path(i: &IShellItem) -> Option<String> {
    unsafe {
        let p = i.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let s = p.to_string().ok();
        CoTaskMemFree(Some(p.0 as _));
        s
    }
}

/// PreDeleteItem không biết trước Windows sẽ xoá hẳn (mục quá lớn vẫn được báo "vào Thùng rác nếu được").
/// FOF_WANTNUKEWARNING bắt Windows phải hỏi trước khi làm vậy; mọi hộp khác đã tắt, nên hộp nào hiện trên luồng này
/// cũng là câu hỏi đó. Luôn trả lời không: đóng hộp = huỷ, mục còn nguyên.
struct Guard(Arc<AtomicBool>, Option<std::thread::JoinHandle<()>>);
impl Guard {
    fn start(seen: Arc<Mutex<Seen>>) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let (s2, tid) = (stop.clone(), unsafe { GetCurrentThreadId() });
        let h = std::thread::spawn(move || {
            while !s2.load(Relaxed) {
                let mut n = 0u32;
                unsafe {
                    let _ = EnumThreadWindows(tid, Some(say_no), LPARAM(&mut n as *mut u32 as isize));
                }
                if n > 0 {
                    seen.lock().unwrap().nuke = true;
                }
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        });
        Self(stop, Some(h))
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        self.0.store(true, Relaxed);
        if let Some(h) = self.1.take() {
            let _ = h.join();
        }
    }
}
unsafe extern "system" fn say_no(h: HWND, n: LPARAM) -> windows::core::BOOL {
    if IsWindowVisible(h).as_bool() {
        *(n.0 as *mut u32) += 1;
        // khoá hộp ngay để một phím Enter đang bấm dở không trả lời "Có"
        let _ = EnableWindow(h, false);
        let _ = PostMessageW(Some(h), WM_CLOSE, WPARAM(0), LPARAM(0));
    }
    true.into()
}

/// Phần gọi Windows. `Ok` = mọi mục báo đã nằm trong Thùng rác.
fn shell_bin(path: &str) -> Result<(), String> {
    let e = |e: windows::core::Error| format!("Windows từ chối: {}", e.message());
    unsafe {
        let w = wide(path);
        let item: IShellItem = SHCreateItemFromParsingName(PCWSTR(w.as_ptr()), None).map_err(|_| "Windows không mở được đường dẫn này (có thể quá dài)".to_string())?;
        if shell_path(&item).is_none_or(|p| low(&p) != low(path)) {
            return Err("Windows hiểu đường dẫn này khác đi nên S.ynk dừng lại".into());
        }
        let op: IFileOperation = CoCreateInstance(&FileOperation, None, CLSCTX_INPROC_SERVER).map_err(e)?;
        op.SetOperationFlags(FOF_ALLOWUNDO | FOFX_RECYCLEONDELETE | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI | FOF_WANTNUKEWARNING | FOF_NO_CONNECTED_ELEMENTS | FOFX_EARLYFAILURE)
            .map_err(e)?;
        let seen = Arc::new(Mutex::new(Seen::default()));
        let sink: IFileOperationProgressSink = Sink(seen.clone()).into();
        op.DeleteItem(&item, &sink).map_err(e)?;
        let guard = Guard::start(seen.clone());
        let ran = op.PerformOperations();
        drop(guard);
        let aborted = op.GetAnyOperationsAborted().map_or(true, |b| b.as_bool());
        let s = seen.lock().unwrap();
        if s.nuke {
            return Err("Windows đòi hỏi thêm (thường là vì định xoá hẳn) nên S.ynk đã dừng".into());
        }
        if ran.is_ok() && !aborted && s.done == 1 && s.bad == 0 {
            return Ok(());
        }
        Err("Windows không chuyển được, thường vì có app đang mở file bên trong".into())
    }
}

/// Đưa vào Thùng rác. `Err` = lý do để hiện cho người dùng.
pub fn to_bin(t: &Ticket) -> Result<(), String> {
    let t = t.clone();
    // Shell cần luồng COM riêng kiểu STA
    std::thread::spawn(move || {
        let r = run(&t);
        let word = match &r {
            Ok(()) => "vao_thung_rac",
            Err(_) if exists(&t.path) => "loi_con_nguyen_cho",
            Err(_) => "loi_khong_con_o_cho_cu",
        };
        crate::cleanup::note("dung_luong", Path::new(&t.path), t.bytes, word);
        r
    })
    .join()
    .unwrap_or_else(|_| Err("Lỗi khi chuyển vào Thùng rác".into()))
}

fn exists(p: &str) -> bool {
    // không đọc được khác với không còn: chỉ coi là mất khi Windows nói rõ
    !matches!(std::fs::symlink_metadata(PathBuf::from(format!(r"\\?\{p}"))), Err(e) if e.kind() == std::io::ErrorKind::NotFound)
}

fn run(t: &Ticket) -> Result<(), String> {
    if let Some(why) = refuse(&t.path, &safe()) {
        return Err(why.into());
    }
    let letter = t.path.chars().next().unwrap_or(' ');
    let ctl = Arc::new(Ctl::default());
    let _busy = dungluong::use_drive(letter, ctl.clone()).ok_or("Ổ đang được tháo")?;
    // giữ tay nắm tới khi xong: nó đi theo đúng mục này dù mục bị đổi tên hay bị tráo
    let (h, id) = identify(&t.path)?;
    if id != t.id {
        return Err(GONE.into());
    }
    // hộp hỏi có thể đã mở rất lâu
    let (bytes, files) = weigh(&t.path, &id, &ctl)?;
    if bytes > t.bytes || files > t.files {
        return Err("Thư mục vừa có thêm file mới, hãy xem lại rồi xoá".into());
    }
    bin_ready(letter, id.volume, bytes)?;
    if ctl.stopped() {
        return Err("Ổ đang được tháo".into());
    }
    let r = unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE);
        let r = shell_bin(&t.path);
        if com.is_ok() {
            CoUninitialize();
        }
        r
    };
    // bằng chứng cuối: chính mục đã kiểm tra nay nằm trong Thùng rác
    if real_path(&h).is_some_and(|p| in_bin(&p)) {
        return Ok(());
    }
    match (r, exists(&t.path)) {
        (Ok(()), _) => Err("Windows báo xong nhưng S.ynk không thấy mục trong Thùng rác. Hãy mở Thùng rác kiểm tra".into()),
        (Err(e), true) => Err(e),
        (Err(_), false) => Err("Mục không còn ở chỗ cũ nhưng Windows không xác nhận nó đã vào Thùng rác. Hãy mở Thùng rác kiểm tra ngay".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s() -> Safe {
        Safe {
            trees: vec![r"C:\Windows".into(), r"D:\Apps\S.ynk".into()],
            homes: vec![r"C:\Users".into(), r"C:\Users\An".into(), r"C:\Users\An\AppData\Local".into(), r"E:\Tài liệu".into()],
            users: vec![r"C:\Users".into()],
        }
    }

    #[test]
    fn noi_duoc_bao_ve() {
        let s = s();
        for bad in [
            "C:",
            r"C:\",
            r"\\may\chung\a",
            r"C:\Windows",
            r"c:\WINDOWS\System32\a.dll",
            r"C:\Users",
            r"C:\users\an",
            r"C:\Users\An\AppData",
            r"C:\Users\Bình",
            r"C:\Users\Default",
            r"C:\Users\An\NTUSER.DAT",
            r"C:\Users\Bình\ntuser.dat.LOG1",
            r"C:\Users\An\AppData\Local",
            r"E:\tài liệu",
            r"D:\Apps",
            r"D:\Apps\S.ynk\x",
            r"D:\$RECYCLE.BIN\a",
            r"D:\Backup\$RECYCLE.BIN\a",
            r"D:\System Volume Information",
            r"C:\pagefile.sys",
            r"D:\Program Files\x",
            r"C:\a\..\Windows",
            r"C:\a\ten ",
            r"C:\a\ten.",
            r"C:\a\\b",
            r"C:\a\b*",
            r"C:/a",
            r"C:\a:b",
            "",
            "x",
        ] {
            assert!(refuse(bad, &s).is_some(), "{bad}");
        }
        for ok in [
            r"C:\WindowsOld",
            r"C:\Users\An\Phim\a.mp4",
            r"C:\Users\An\Phim\ntuser.dat",
            r"C:\Users\An\ntuser",
            r"C:\Users\An\AppData\Local\Temp\x",
            r"E:\Tài liệu\cũ",
            r"D:\Apps2",
            r"D:\a\pagefile.sys",
            r"D:\Games\boot",
        ] {
            assert_eq!(refuse(ok, &s), None, "{ok}");
        }
        assert!(refuse(&format!(r"D:\{}", "x".repeat(256)), &s).is_none() && refuse(&format!(r"D:\{}", "x".repeat(257)), &s).is_some());
        assert!(in_bin(r"C:\$Recycle.Bin\S-1\$R1.txt") && !in_bin(r"D:\Backup\$RECYCLE.BIN\a") && !in_bin(""));
        // danh sách thật của máy đang chạy
        let real = safe();
        for k in ["SystemRoot", "USERPROFILE", "LOCALAPPDATA", "APPDATA", "ProgramFiles", "ProgramData"] {
            let p = std::env::var(k).unwrap();
            assert!(refuse(&p, &real).is_some(), "{k}");
        }
        assert!(
            refuse(&format!(r"{}\Desktop", std::env::var("USERPROFILE").unwrap()), &Safe { homes: vec![known(&FOLDERID_Desktop).unwrap()], ..Default::default() }).is_some()
                || !known(&FOLDERID_Desktop).unwrap().starts_with("C:")
        );
    }

    #[test]
    fn suc_chua() {
        assert!(fits(5 << 20, 0, Some(5)).is_ok());
        assert!(fits((5 << 20) + 1, 0, Some(5)).is_err());
        assert!(fits(2 << 20, 4 << 20, Some(5)).is_err(), "không được đẩy mục cũ ra");
        assert!(fits(u64::MAX, 1, Some(5)).is_err());
        assert!(fits(1, 0, None).is_ok());
        assert!(fits(1, 1, None).is_err(), "không rõ sức chứa mà đang có mục cũ");
    }

    #[test]
    fn thu_muc_phai_lay_lai_duoc_du() {
        assert!(whole(false, false, false).is_ok());
        assert!(whole(true, false, false).is_err() && whole(false, true, false).is_err() && whole(false, false, true).is_err());
    }

    /// File con chỉ nằm trên mây (mang thuộc tính OFFLINE): cả thư mục bị từ chối.
    #[test]
    fn thu_muc_co_file_tren_may() {
        let d = std::env::temp_dir().join(format!("synk-may-{}", std::process::id()));
        std::fs::create_dir_all(d.join("con")).unwrap();
        let f = d.join("con").join("a.bin");
        std::fs::write(&f, "x").unwrap();
        let p = std::fs::canonicalize(&d).unwrap().to_string_lossy().trim_start_matches(r"\\?\").to_string();
        let (_h, id) = identify(&p).unwrap();
        assert_eq!(weigh(&p, &id, &Ctl::default()), Ok((1, 1)));
        let w = wide(&f.to_string_lossy());
        unsafe { SetFileAttributesW(PCWSTR(w.as_ptr()), FILE_ATTRIBUTE_OFFLINE) }.unwrap();
        // exFAT không lưu thuộc tính này: bỏ qua phần đó
        let kept = unsafe { GetFileAttributesW(PCWSTR(w.as_ptr())) } & FILE_ATTRIBUTE_OFFLINE.0 != 0;
        assert!(!kept || weigh(&p, &id, &Ctl::default()).unwrap_err().contains("trên mây"));
        // tháo ổ (hoặc Esc) dừng được lúc đang đo
        let c = Ctl::default();
        c.stop();
        assert!(weigh(&p, &id, &c).unwrap_err().contains("Đã dừng"));
        drop(_h);
        let _ = std::fs::remove_dir_all(&d);
    }

    /// Mô-đun này không được có đường xoá hẳn.
    #[test]
    fn khong_co_duong_xoa_han() {
        let code = include_str!("thungrac.rs").split("#[cfg(test)]").next().unwrap();
        for bad in ["remove_file", "remove_dir", "DeleteFileW", "RemoveDirectory", "SHFileOperation", "SHEmptyRecycleBin", "cl_recycle", "fs::write", "rename("] {
            assert!(!code.contains(bad), "{bad}");
        }
    }

    /// Thử thật trên ổ: tạo file riêng trong thư mục tạm, đưa vào Thùng rác (khôi phục thì thử tay).
    /// `SYNK_THU=G:\tam cargo test -- --ignored thu_that --nocapture --test-threads=1`
    #[test]
    #[ignore]
    fn thu_that() {
        let base = std::env::var("SYNK_THU").map(PathBuf::from).unwrap_or_else(|_| PathBuf::from(std::env::var("USERPROFILE").unwrap()));
        let top = base.join(format!("synk-thu-{}", std::process::id()));
        std::fs::create_dir_all(&top).unwrap();
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let tag = std::process::id();

        // 1. file thường, tên có dấu
        let a = top.join(format!("tệp thử {tag}.txt"));
        std::fs::write(&a, "noi dung a").unwrap();
        let t = prepare(&s(&a), Arc::default()).unwrap();
        assert_eq!((t.dir, t.bytes, t.files), (false, 10, 1));
        to_bin(&t).unwrap();
        assert!(!a.exists());
        println!("1 file: vao thung rac");

        // 2. thư mục có file bên trong
        let d = top.join(format!("thư mục {tag}"));
        std::fs::create_dir_all(d.join("con")).unwrap();
        std::fs::write(d.join("con").join("b.bin"), vec![7; 5000]).unwrap();
        let t = prepare(&s(&d), Arc::default()).unwrap();
        assert_eq!((t.dir, t.bytes, t.files), (true, 5000, 1));
        to_bin(&t).unwrap();
        assert!(!d.exists());
        println!("2 thu muc: vao thung rac");

        // 3. file đổi sau khi hỏi: từ chối, còn nguyên
        let c = top.join("c.txt");
        std::fs::write(&c, "cu").unwrap();
        let t = prepare(&s(&c), Arc::default()).unwrap();
        std::fs::remove_file(&c).unwrap();
        std::fs::write(&c, "moi hon").unwrap();
        assert_eq!(to_bin(&t), Err(GONE.into()));
        assert_eq!(std::fs::read_to_string(&c).unwrap(), "moi hon");
        println!("3 file bi doi: tu choi");

        // 4. file đang bị app khác giữ: lỗi, còn nguyên
        use std::os::windows::fs::OpenOptionsExt;
        let hold = std::fs::OpenOptions::new().read(true).share_mode(1).open(&c).unwrap();
        let t = prepare(&s(&c), Arc::default()).unwrap();
        println!("4 file dang mo: {:?}", to_bin(&t));
        assert!(c.exists());
        drop(hold);

        // 5. thư mục có một file đang mở: không được mất file nào
        let e = top.join("e");
        std::fs::create_dir_all(&e).unwrap();
        for i in 0..5 {
            std::fs::write(e.join(format!("{i}.txt")), "x").unwrap();
        }
        let hold = std::fs::OpenOptions::new().read(true).share_mode(1).open(e.join("2.txt")).unwrap();
        let t = prepare(&s(&e), Arc::default()).unwrap();
        println!("5 thu muc co file dang mo: {:?}, con lai {}", to_bin(&t), std::fs::read_dir(&e).unwrap().count());
        assert_eq!(std::fs::read_dir(&e).unwrap().count(), 5);
        drop(hold);

        // 6. cha bị tráo thành liên kết: từ chối
        let (p1, p2) = (top.join("p1"), top.join("p2"));
        std::fs::create_dir_all(&p1).unwrap();
        std::fs::write(p1.join("f.txt"), "that").unwrap();
        if std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(&p2).arg(&p1).output().is_ok_and(|o| o.status.success()) {
            println!("6 qua lien ket: {:?}", prepare(&s(&p2.join("f.txt")), Arc::default()).err().unwrap());
            println!("6 chinh lien ket: {:?}", prepare(&s(&p2), Arc::default()).err().unwrap());
            std::fs::remove_dir(&p2).unwrap();
        }
        assert!(p1.join("f.txt").exists());

        // 7. ổ đang tháo: từ chối
        let t = prepare(&s(&c), Arc::default()).unwrap();
        let g = dungluong::hold_drive(s(&c).chars().next().unwrap());
        assert_eq!(to_bin(&t), Err("Ổ đang được tháo".into()));
        drop(g);
        assert!(c.exists());
        println!("7 o dang thao: tu choi");

        // 8. trang web lưu về: xoá x.html không được kéo theo thư mục x_files
        let web = top.join("x.html");
        std::fs::write(&web, "<p>").unwrap();
        std::fs::create_dir_all(top.join("x_files")).unwrap();
        std::fs::write(top.join("x_files").join("a.css"), "a").unwrap();
        to_bin(&prepare(&s(&web), Arc::default()).unwrap()).unwrap();
        assert!(!web.exists() && top.join("x_files").join("a.css").exists());
        println!("8 x.html di, x_files con nguyen");

        // 9. thư mục có thêm file sau khi hỏi
        let t = prepare(&s(&e), Arc::default()).unwrap();
        std::fs::write(e.join("moi.txt"), "moi").unwrap();
        println!("9 thu muc phinh ra: {:?}", to_bin(&t));
        assert_eq!(std::fs::read_dir(&e).unwrap().count(), 6);
        println!("CON LAI trong {}", top.display());
    }

    /// File thưa lớn hơn sức chứa Thùng rác: cả hai lớp đều phải chặn. Chỉ chạy trên ổ có Thùng rác đang trống.
    /// `SYNK_THU_LON=F:\\ cargo test -- --ignored thu_qua_co --nocapture`
    #[test]
    #[ignore]
    fn thu_qua_co() {
        use std::os::windows::io::AsRawHandle;
        let Ok(base) = std::env::var("SYNK_THU_LON") else {
            return;
        };
        let letter = base.chars().next().unwrap();
        let root = wide(&format!("{letter}:\\"));
        let mut q = SHQUERYRBINFO { cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32, ..Default::default() };
        unsafe { SHQueryRecycleBinW(PCWSTR(root.as_ptr()), &mut q) }.unwrap();
        assert_eq!({ q.i64NumItems }, 0, "Thùng rác của ổ này không trống, không thử");
        let top = PathBuf::from(base).join(format!("synk-thu-lon-{}", std::process::id()));
        std::fs::create_dir_all(&top).unwrap();
        let f = top.join("lon.bin");
        let h = std::fs::File::create(&f).unwrap();
        unsafe { windows::Win32::System::IO::DeviceIoControl(HANDLE(h.as_raw_handle()), windows::Win32::System::Ioctl::FSCTL_SET_SPARSE, None, 0, None, 0, None, None) }.unwrap();
        h.set_len(60 << 30).unwrap();
        drop(h);
        let p = f.to_string_lossy().into_owned();
        println!("lop 1: {:?}", prepare(&p, Arc::default()).err());
        assert!(prepare(&p, Arc::default()).is_err());
        // bỏ qua lớp 1, gọi thẳng phần Windows: cả file lẫn thư mục chứa nó
        for p2 in [p.clone(), top.to_string_lossy().into_owned()] {
            let r = std::thread::spawn(move || unsafe {
                CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
                let r = shell_bin(&p2);
                CoUninitialize();
                r
            })
            .join()
            .unwrap();
            println!("lop 2: {r:?}, file con: {}", f.exists());
            assert!(r.as_ref().is_err_and(|e| e.contains("đòi hỏi thêm")) && f.exists());
        }
        std::fs::remove_file(&f).unwrap();
        std::fs::remove_dir(&top).unwrap();
    }

    fn sta<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
        std::thread::spawn(move || unsafe {
            CoInitializeEx(None, COINIT_APARTMENTTHREADED).unwrap();
            let r = f();
            CoUninitialize();
            r
        })
        .join()
        .unwrap()
    }

    /// Thùng rác tắt, KHÔNG đổi cài đặt của máy: HKCU của riêng tiến trình này trỏ sang một nhánh tạm (tự mất khi khởi động lại).
    /// Phải chạy một mình: `SYNK_THU_TAT=F:\tam cargo test -- --ignored thu_tat_thung_rac --nocapture`
    #[test]
    #[ignore]
    fn thu_tat_thung_rac() {
        use windows::Win32::System::Registry::*;
        let Ok(base) = std::env::var("SYNK_THU_TAT") else { return };
        let letter = base.chars().next().unwrap();
        let root = wide(&format!("{letter}:\\"));
        let mut vol = [0u16; 64];
        unsafe { GetVolumeNameForVolumeMountPointW(PCWSTR(root.as_ptr()), &mut vol) }.unwrap();
        let vol = String::from_utf16_lossy(&vol);
        let guid = vol.split_once('{').unwrap().1.split_once('}').unwrap().0.to_string();
        const BIN: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\BitBucket";
        const POL: &str = r"Software\Microsoft\Windows\CurrentVersion\Policies\Explorer";
        let make = |top: HKEY, k: &str| unsafe {
            let (k, mut h) = (wide(k), HKEY::default());
            RegCreateKeyExW(top, PCWSTR(k.as_ptr()), None, None, REG_OPTION_VOLATILE, KEY_ALL_ACCESS, None, &mut h, None).ok().unwrap();
            h
        };
        let put = |h: HKEY, n: &str, v: u32| unsafe {
            let n = wide(n);
            RegSetValueExW(h, PCWSTR(n.as_ptr()), None, REG_DWORD, Some(&v.to_le_bytes())).ok().unwrap()
        };
        let temp = make(HKEY_CURRENT_USER, &format!(r"Software\synk-thu-{}", std::process::id()));
        let (bin, pol) = (make(temp, &format!(r"{BIN}\Volume\{{{guid}}}")), make(temp, POL));
        put(bin, "MaxCapacity", 5000);
        unsafe { RegOverridePredefKey(HKEY_CURRENT_USER, Some(temp)) }.ok().unwrap();

        let top = PathBuf::from(&base).join(format!("synk-thu-tat-{}", std::process::id()));
        std::fs::create_dir_all(&top).unwrap();
        let pick = std::env::var("CA").unwrap_or_default();
        for (name, nuke, rule) in [("bat", 0, 0), ("tat theo o", 1, 0), ("tat theo chinh sach", 0, 1)].into_iter().filter(|c| pick.is_empty() || c.0 == pick) {
            put(bin, "NukeOnDelete", nuke);
            put(pol, "NoRecycleFiles", rule);
            for dir in [false, true] {
                let f = top.join(format!("{name} {dir}"));
                if dir {
                    std::fs::create_dir_all(&f).unwrap();
                    std::fs::write(f.join("a.txt"), "x").unwrap();
                } else {
                    std::fs::write(&f, "x").unwrap();
                }
                let p = f.to_string_lossy().into_owned();
                let one = prepare(&p, Arc::default()).err();
                let p2 = p.clone();
                let two = sta(move || shell_bin(&p2));
                println!("{name}, thu muc={dir}: lop 1 {one:?} | lop 2 {two:?} | con {}", f.exists());
                if nuke + rule == 0 {
                    assert!(one.is_none() && two.is_ok() && !f.exists());
                } else {
                    assert!(one.is_some(), "lớp 1 phải từ chối");
                    // hoặc giữ nguyên, hoặc đã vào Thùng rác thật (shell_bin chỉ báo Ok khi thấy mục trong đó)
                    assert!(two.is_ok() != f.exists(), "mất file mà không vào Thùng rác");
                }
            }
        }
        unsafe {
            let _ = RegOverridePredefKey(HKEY_CURRENT_USER, None);
            let k = wide(&format!(r"Software\synk-thu-{}", std::process::id()));
            let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()));
        }
    }

    /// Các ca lạ, chạy thật: `SYNK_THU=G:\tam cargo test -- --ignored thu_ca_la --nocapture`
    #[test]
    #[ignore]
    fn thu_ca_la() {
        let Ok(base) = std::env::var("SYNK_THU") else { return };
        let top = PathBuf::from(base).join(format!("synk-thu-la-{}", std::process::id()));
        std::fs::create_dir_all(&top).unwrap();
        let s = |p: &Path| p.to_string_lossy().into_owned();
        let attr = |p: &Path, a: FILE_FLAGS_AND_ATTRIBUTES| unsafe {
            let w = wide(&p.to_string_lossy());
            SetFileAttributesW(PCWSTR(w.as_ptr()), a).unwrap();
        };
        let go = |what: &str, p: &Path| {
            let r = prepare(&s(p), Arc::default()).and_then(|t| to_bin(&t));
            println!("{what}: {r:?}, con {}", p.exists());
            // không bao giờ được vừa báo lỗi vừa mất, hay vừa báo xong vừa còn
            assert_eq!(r.is_ok(), !p.exists(), "{what}");
            r.is_ok()
        };
        for n in ["mèo 🐱 ＡＢ.txt", "e\u{301} to hop.txt", "%TEMP% & 'nháy' ;,=[]{}.txt", "khong duoi", ".an", "a.b.c.tar.gz", "CON1.txt"] {
            let f = top.join(n);
            std::fs::write(&f, "x").unwrap();
            assert!(go(n, &f));
        }
        let f = top.join("rong 0 byte.bin");
        std::fs::write(&f, "").unwrap();
        assert!(go("rong", &f));
        let f = top.join("chi doc.txt");
        std::fs::write(&f, "x").unwrap();
        attr(&f, FILE_ATTRIBUTE_READONLY);
        go("chi doc", &f);
        let f = top.join("an.txt");
        std::fs::write(&f, "x").unwrap();
        attr(&f, FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM);
        go("an + he thong (khong o goc o)", &f);
        let d = top.join("thu muc rong");
        std::fs::create_dir_all(&d).unwrap();
        assert!(go("thu muc rong", &d));
        let d = top.join("nhieu file");
        std::fs::create_dir_all(&d).unwrap();
        for i in 0..3000 {
            std::fs::write(d.join(format!("{i}.txt")), "x").unwrap();
        }
        assert!(go("3000 file", &d));
        // có file chỉ đọc bên trong
        let d = top.join("co file chi doc");
        std::fs::create_dir_all(&d).unwrap();
        std::fs::write(d.join("r.txt"), "x").unwrap();
        attr(&d.join("r.txt"), FILE_ATTRIBUTE_READONLY);
        go("thu muc co file chi doc", &d);
        // liên kết bên trong: đích ở ngoài phải còn nguyên
        let (d, out) = (top.join("co lien ket"), top.join("dich"));
        std::fs::create_dir_all(&d).unwrap();
        std::fs::create_dir_all(&out).unwrap();
        std::fs::write(out.join("quy.txt"), "quy").unwrap();
        if std::process::Command::new("cmd").args(["/c", "mklink", "/J"]).arg(d.join("lk")).arg(&out).output().is_ok_and(|o| o.status.success()) {
            go("thu muc co lien ket", &d);
            assert_eq!(std::fs::read_to_string(out.join("quy.txt")).unwrap(), "quy", "đích của liên kết bị đụng");
        }
        // đường dẫn dài hơn 260
        let mut d = PathBuf::from(format!(r"\\?\{}", s(&top)));
        let first = d.join("dai");
        for _ in 0..6 {
            d = d.join(if d == PathBuf::from(format!(r"\\?\{}", s(&top))) { "dai".to_string() } else { "x".repeat(60) });
        }
        std::fs::create_dir_all(&d).unwrap();
        let deep = d.join("sau.txt");
        std::fs::write(&deep, "x").unwrap();
        let p = s(&deep).trim_start_matches(r"\\?\").to_string();
        let r = prepare(&p, Arc::default()).and_then(|t| to_bin(&t));
        println!("file sau {} ky tu: {r:?}, con {}", p.len(), deep.exists());
        assert_eq!(r.is_ok(), !deep.exists());
        let p = s(&first).trim_start_matches(r"\\?\").to_string();
        let r = prepare(&p, Arc::default()).and_then(|t| to_bin(&t));
        println!("thu muc chua duong dan dai: {r:?}, con {}", first.exists());
        assert_eq!(r.is_ok(), !first.exists());
        // hai mục cùng lúc
        let v: Vec<_> = (0..8)
            .map(|i| {
                let f = top.join(format!("cung luc {i}.txt"));
                std::fs::write(&f, "x").unwrap();
                let p = s(&f);
                (f, std::thread::spawn(move || prepare(&p, Arc::default()).and_then(|t| to_bin(&t))))
            })
            .collect();
        for (f, h) in v {
            assert_eq!(h.join().unwrap(), Ok(()));
            assert!(!f.exists());
        }
        println!("8 muc cung luc: xong");
        // tạo lại file cùng tên ngay sau khi chuyển, chuyển tiếp: cả hai đều phải lấy lại được
        let f = top.join("trung ten.txt");
        for v in ["mot", "hai"] {
            std::fs::write(&f, v).unwrap();
            assert!(go("trung ten", &f));
        }
    }

    /// Chỉ xem luật từ chối trên các thư mục thật của máy, không đụng gì.
    #[test]
    #[ignore]
    fn xem_luat_may_nay() {
        let s = safe();
        let me = std::env::var("USERPROFILE").unwrap();
        for d in [r"C:\".to_string(), me.clone(), format!(r"{me}\AppData\Local"), format!(r"{me}\AppData")] {
            println!("== {d}");
            for e in std::fs::read_dir(&d).unwrap().flatten() {
                let p = e.path().to_string_lossy().into_owned();
                let why = refuse(&p, &s).map(str::to_string).or_else(|| identify(&p).err());
                println!("{} {p}", if why.is_some() { "CAM " } else { "cho " });
            }
        }
    }
}
