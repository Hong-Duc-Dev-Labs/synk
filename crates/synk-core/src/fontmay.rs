//! Font đã cài trong Windows — màn "Quản lý font" của cửa sổ chính.
//! Nguồn: sổ đăng ký `Software\Microsoft\Windows NT\CurrentVersion\Fonts` của máy (HKLM → `C:\Windows\Fonts`)
//! và của riêng người dùng (HKCU → `%LOCALAPPDATA%\Microsoft\Windows\Fonts`, cài bằng "Install for me only").
//! Tên họ / kiểu đọc trong chính file font (fonts::face_names_at — chỉ đọc đầu file + bảng `name`), tách hẳn
//! với [`crate::fonts`] (font trên ổ USB nạp tạm). Cài font: chép vào thư mục font của tài khoản + ghi HKCU Fonts;
//! gỡ: chỉ gỡ được font cài riêng của tài khoản (không đụng C:\Windows\Fonts cần quyền admin).
//! Quét ở luồng riêng, xong gửi `sink::Event::FontMay` (giao diện đọc lại [`state`]).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use windows::core::{PCWSTR, PWSTR};
use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::Graphics::Gdi::{AddFontResourceW, RemoveFontResourceW};
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegEnumValueW, RegOpenKeyExW, RegSetKeyValueW, HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, KEY_READ, KEY_WRITE,
    REG_EXPAND_SZ, REG_SZ,
};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, HWND_BROADCAST, WM_FONTCHANGE};

use crate::fonts::EXTS;
use crate::util::{from_wide, wide};

const FONTS_KEY: &str = r"Software\Microsoft\Windows NT\CurrentVersion\Fonts";

/// Một file font của một họ.
#[derive(Serialize, Clone)]
pub struct FFile {
    pub path: String,
    pub name: String,
    pub bytes: u64,
    /// true = font của máy (HKLM), false = chỉ người dùng này (HKCU)
    pub sys: bool,
}

/// Một họ font (nhiều mặt chữ: Regular, Bold… có thể nằm trong 1 hoặc nhiều file, kể cả .ttc).
#[derive(Serialize, Clone)]
pub struct FFam {
    pub name: String,
    /// kiểu đã thấy, giữ thứ tự trong file font
    pub styles: Vec<String>,
    pub files: Vec<FFile>,
    pub sys: bool,
    pub user: bool,
}

#[derive(Serialize, Clone)]
pub struct State {
    /// idle · scanning · done · error
    pub status: &'static str,
    pub fams: Vec<FFam>,
    /// tổng số mặt chữ (Regular + Bold + …)
    pub faces: usize,
    pub files: usize,
    pub bytes: u64,
    /// số file đọc không được (thiếu / hỏng)
    pub skipped: usize,
    pub at: u64,
    pub err: String,
}

impl Default for State {
    fn default() -> Self {
        Self { status: "idle", fams: Vec::new(), faces: 0, files: 0, bytes: 0, skipped: 0, at: 0, err: String::new() }
    }
}

static ST: Mutex<Option<State>> = Mutex::new(None);
static SCANNING: AtomicBool = AtomicBool::new(false);

/// `%WINDIR%\Fonts`
pub fn sys_dir() -> PathBuf {
    Path::new(&std::env::var("WINDIR").unwrap_or_else(|_| r"C:\Windows".into())).join("Fonts")
}

fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

/// mọi giá trị REG_SZ / REG_EXPAND_SZ của khoá font dưới `root` (dữ liệu = tên file hoặc đường dẫn đầy đủ)
fn reg_values(root: HKEY) -> Vec<String> {
    let mut out = Vec::new();
    let w = wide(FONTS_KEY);
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(root, PCWSTR(w.as_ptr()), Some(0), KEY_READ, &mut key) } != ERROR_SUCCESS {
        return out;
    }
    for i in 0.. {
        let mut name = vec![0u16; 1024];
        let mut nlen = name.len() as u32;
        let mut data = vec![0u8; 16384];
        let mut dlen = data.len() as u32;
        let mut ty = 0u32;
        let r = unsafe { RegEnumValueW(key, i, Some(windows::core::PWSTR(name.as_mut_ptr())), &mut nlen, None, Some(&mut ty), Some(data.as_mut_ptr()), Some(&mut dlen)) };
        if r != ERROR_SUCCESS {
            break;
        }
        if ty == REG_SZ.0 || ty == REG_EXPAND_SZ.0 {
            data.truncate(dlen as usize);
            let u: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
            let s = from_wide(&u);
            let s = if ty == REG_EXPAND_SZ.0 { crate::startup::expand(&s) } else { s };
            if !s.trim().is_empty() {
                out.push(s);
            }
        }
    }
    unsafe {
        let _ = RegCloseKey(key);
    }
    out
}

/// dữ liệu sổ đăng ký → đường dẫn file font (bỏ .fon và file không phải font)
fn font_path(data: &str) -> Option<PathBuf> {
    let s = data.trim();
    if s.is_empty() {
        return None;
    }
    let full = s.as_bytes().get(1) == Some(&b':') || s.starts_with(r"\\");
    let p = if full { PathBuf::from(s) } else { sys_dir().join(s) };
    let ext = p.extension()?.to_str()?.to_ascii_lowercase();
    EXTS.contains(&ext.as_str()).then_some(p)
}

fn scan() -> State {
    let mut seen = std::collections::HashSet::new();
    let mut fams: BTreeMap<String, FFam> = BTreeMap::new();
    let (mut files, mut bytes, mut faces, mut skipped) = (0usize, 0u64, 0usize, 0usize);
    for (root, sys) in [(HKEY_LOCAL_MACHINE, true), (HKEY_CURRENT_USER, false)] {
        for data in reg_values(root) {
            let Some(p) = font_path(&data) else { continue };
            if !seen.insert(p.display().to_string().to_ascii_lowercase()) {
                continue;
            }
            let Ok(md) = std::fs::metadata(&p) else {
                skipped += 1;
                continue;
            };
            let names = crate::fonts::face_names_at(&p);
            if names.is_empty() {
                skipped += 1;
                continue;
            }
            files += 1;
            bytes += md.len();
            faces += names.len();
            let name = p.file_name().map(|s| s.to_string_lossy().to_string()).unwrap_or_default();
            let path = p.display().to_string();
            for (fam, style) in names {
                let e = fams.entry(fam.to_lowercase()).or_insert_with(|| FFam { name: fam.clone(), styles: Vec::new(), files: Vec::new(), sys: false, user: false });
                if !e.styles.iter().any(|x| x.eq_ignore_ascii_case(&style)) {
                    e.styles.push(style);
                }
                if !e.files.iter().any(|f| f.path.eq_ignore_ascii_case(&path)) {
                    e.files.push(FFile { path: path.clone(), name: name.clone(), bytes: md.len(), sys });
                }
                if sys {
                    e.sys = true;
                } else {
                    e.user = true;
                }
            }
        }
    }
    State { status: "done", fams: fams.into_values().collect(), faces, files, bytes, skipped, at: now_ms(), err: String::new() }
}

/// Kết quả quét gần nhất (`Status::idle` = chưa quét lần nào). Bản sao — giao diện giữ lấy, không giữ khoá.
pub fn state() -> State {
    ST.lock().unwrap().clone().unwrap_or_default()
}

/// (đang quét?, số họ) — rẻ, cho dòng phụ ô tiện ích ở Trang chủ.
pub fn brief() -> (bool, usize) {
    let g = ST.lock().unwrap();
    (g.as_ref().is_some_and(|s| s.status == "scanning") || SCANNING.load(Ordering::Relaxed), g.as_ref().map_or(0, |s| s.fams.len()))
}

fn spawn() {
    let r = std::thread::Builder::new().name("synk-fontmay".into()).spawn(|| {
        let s = scan();
        *ST.lock().unwrap() = Some(s);
        SCANNING.store(false, Ordering::SeqCst);
        crate::sink::emit(crate::sink::Event::FontMay);
    });
    if r.is_err() {
        SCANNING.store(false, Ordering::SeqCst);
        *ST.lock().unwrap() = Some(State { status: "error", err: "Không tạo được luồng quét font".into(), ..State::default() });
        crate::sink::emit(crate::sink::Event::FontMay);
    }
}

/// Quét nếu chưa có kết quả (mở màn Quản lý font lần đầu). Trả true nếu vừa bắt đầu quét.
pub fn scan_if_needed() -> bool {
    if ST.lock().unwrap().is_some() {
        return false;
    }
    start()
}

/// Quét lại (nút Quét lại). Đang quét thì bỏ qua.
pub fn rescan() -> bool {
    start()
}

fn start() -> bool {
    if SCANNING.swap(true, Ordering::SeqCst) {
        return false;
    }
    if let Some(s) = ST.lock().unwrap().as_mut() {
        s.status = "scanning";
        s.err.clear();
    }
    crate::sink::emit(crate::sink::Event::FontMay);
    spawn();
    true
}

/// Mở Explorer và chọn đúng file font.
pub fn reveal(path: &str) {
    let _ = std::process::Command::new("explorer.exe").arg(format!("/select,{path}")).spawn();
}

/// Mở một thư mục bằng Explorer.
pub fn open_dir(dir: &Path) {
    let _ = std::process::Command::new("explorer.exe").arg(dir).spawn();
}

/// Thư mục font cài riêng cho tài khoản này (`%LOCALAPPDATA%\Microsoft\Windows\Fonts`).
pub fn user_dir() -> PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_default().join("Microsoft").join("Windows").join("Fonts")
}

fn notify_font_change() {
    unsafe {
        let _ = PostMessageW(Some(HWND_BROADCAST), WM_FONTCHANGE, windows::Win32::Foundation::WPARAM(0), windows::Win32::Foundation::LPARAM(0));
    }
}

fn reg_set_user(value: &str, data: &str) -> Result<(), String> {
    let (k, v) = (wide(FONTS_KEY), wide(value));
    let d: Vec<u16> = data.encode_utf16().chain(std::iter::once(0)).collect();
    let bytes = unsafe { std::slice::from_raw_parts(d.as_ptr() as *const u8, d.len() * 2) };
    let r = unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), PCWSTR(v.as_ptr()), REG_SZ.0, Some(bytes.as_ptr() as _), bytes.len() as u32) };
    if r == ERROR_SUCCESS {
        Ok(())
    } else {
        Err(format!("không ghi được sổ đăng ký font (mã {})", r.0))
    }
}

/// Cài font vào tài khoản này: chép file vào thư mục font của người dùng + ghi HKCU Fonts + báo Windows.
pub fn install_fonts(paths: &[PathBuf]) -> Result<String, String> {
    if paths.is_empty() {
        return Ok("Chưa chọn font nào".into());
    }
    let dir = user_dir();
    std::fs::create_dir_all(&dir).map_err(|e| format!("không tạo được thư mục font: {e}"))?;
    let (mut ok, mut skip) = (0usize, 0usize);
    let mut errs: Vec<String> = Vec::new();
    for src in paths {
        let ext = src.extension().and_then(|e| e.to_str()).unwrap_or("").to_ascii_lowercase();
        if !EXTS.contains(&ext.as_str()) {
            skip += 1;
            continue;
        }
        let names = crate::fonts::face_names_at(src);
        if names.is_empty() {
            skip += 1;
            errs.push(format!("{}: không đọc được tên font", src.display()));
            continue;
        }
        let Some(fname) = src.file_name() else {
            skip += 1;
            continue;
        };
        let dest = dir.join(fname);
        if let Err(e) = std::fs::copy(src, &dest) {
            skip += 1;
            errs.push(format!("{}: {e}", src.display()));
            continue;
        }
        let wd = wide(&dest.display().to_string());
        unsafe {
            AddFontResourceW(PCWSTR(wd.as_ptr()));
        }
        let typ = if ext == "otf" { "OpenType" } else { "TrueType" };
        let mut registered = false;
        for (fam, style) in &names {
            let value = if style.is_empty() || style.eq_ignore_ascii_case("Regular") {
                format!("{fam} ({typ})")
            } else {
                format!("{fam} {style} ({typ})")
            };
            match reg_set_user(&value, &dest.display().to_string()) {
                Ok(()) => registered = true,
                Err(e) => errs.push(format!("{value}: {e}")),
            }
        }
        if registered {
            ok += 1;
        } else {
            skip += 1;
        }
    }
    if ok > 0 {
        notify_font_change();
        rescan();
    }
    let mut msg = format!("Đã cài {ok} font vào tài khoản này");
    if skip > 0 {
        msg.push_str(&format!(" · bỏ qua {skip}"));
    }
    if let Some(e) = errs.first() {
        msg.push_str(&format!(" ({e})"));
    }
    Ok(msg)
}

/// Gỡ font cài riêng của tài khoản (chỉ file trong `%LOCALAPPDATA%\Microsoft\Windows\Fonts`).
pub fn uninstall_font(path: &Path) -> Result<String, String> {
    let dir = user_dir().canonicalize().unwrap_or_else(|_| user_dir());
    let canon = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
    if !canon.starts_with(&dir) {
        return Err("Chỉ gỡ được font cài riêng cho tài khoản này (font hệ thống cần quyền admin).".into());
    }
    // xoá các giá trị HKCU Fonts trỏ tới file này
    let fname = canon.file_name().and_then(|s| s.to_str()).unwrap_or("");
    // bỏ tiền tố \\?\ của canonicalize: sổ đăng ký, GDI và Thùng rác đều dùng đường dẫn thường
    let full = canon.display().to_string();
    let full = full.strip_prefix(r"\\?\").map(String::from).unwrap_or(full);
    let mut del: Vec<String> = Vec::new();
    let k = wide(FONTS_KEY);
    let mut key = HKEY::default();
    if unsafe { RegOpenKeyExW(HKEY_CURRENT_USER, PCWSTR(k.as_ptr()), Some(0), KEY_READ | KEY_WRITE, &mut key) } == ERROR_SUCCESS {
        for i in 0.. {
            let mut name = vec![0u16; 1024];
            let mut nlen = name.len() as u32;
            let mut data = vec![0u8; 16384];
            let mut dlen = data.len() as u32;
            let mut ty = 0u32;
            let r = unsafe { RegEnumValueW(key, i, Some(PWSTR(name.as_mut_ptr())), &mut nlen, None, Some(&mut ty), Some(data.as_mut_ptr()), Some(&mut dlen)) };
            if r != ERROR_SUCCESS {
                break;
            }
            if ty == REG_SZ.0 || ty == REG_EXPAND_SZ.0 {
                data.truncate(dlen as usize);
                let u: Vec<u16> = data.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
                let s = from_wide(&u);
                let matches = s.eq_ignore_ascii_case(&full) || s.eq_ignore_ascii_case(fname) || s.ends_with(&format!("\\{fname}"));
                if matches && !fname.is_empty() {
                    del.push(from_wide(&name[..nlen as usize]));
                }
            }
        }
        for v in &del {
            let w = wide(v);
            unsafe {
                let _ = RegDeleteValueW(key, PCWSTR(w.as_ptr()));
            }
        }
        unsafe {
            let _ = RegCloseKey(key);
        }
    }
    let w = wide(&full);
    unsafe {
        let _ = RemoveFontResourceW(PCWSTR(w.as_ptr()));
    }
    // vào Thùng rác chứ không xoá hẳn: gỡ nhầm thì lấy lại được
    let moved = crate::cleanup::cl_recycle(full);
    notify_font_change();
    rescan();
    match moved {
        Ok(()) => Ok("Đã gỡ font, file nằm trong Thùng rác".into()),
        Err(_) => Err(format!("Đã bỏ {fname} khỏi danh sách font nhưng file vẫn còn vì có app đang dùng. Đóng app đó rồi gỡ lại")),
    }
}

/// Mở hộp chọn font rồi cài các file được chọn (chạy hộp thoại trên luồng STA riêng).
pub fn pick_and_install_fonts(owner: isize, start: PathBuf) -> Result<String, String> {
    let picked = std::thread::spawn(move || crate::caidat::pick_files(owner, &start, "Chọn font để cài (.ttf, .otf, .ttc)"))
        .join()
        .map_err(|_| "lỗi hộp chọn font".to_string())??;
    install_fonts(&picked)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_ten_chi_dau_file_giong_doc_ca_file() {
        let f = sys_dir().join("arial.ttf");
        if !f.exists() {
            return;
        }
        let all = crate::fonts::face_names(&std::fs::read(&f).unwrap());
        assert_eq!(crate::fonts::face_names_at(&f), all);
        assert!(all.iter().any(|(n, _)| n == "Arial"));
        let ttc = sys_dir().join("cambria.ttc");
        if ttc.exists() {
            assert_eq!(crate::fonts::face_names_at(&ttc), crate::fonts::face_names(&std::fs::read(&ttc).unwrap()));
        }
        assert!(crate::fonts::face_names_at(&sys_dir().join("khong-co-file-nay.ttf")).is_empty());
    }

    #[test]
    fn quet_font_cua_may() {
        let s = scan();
        assert_eq!(s.status, "done");
        assert!(s.files > 0 && s.faces > 0, "files={} faces={}", s.files, s.faces);
        assert!(s.fams.iter().any(|f| f.name == "Arial"), "không thấy Arial trong {} họ", s.fams.len());
        let a = s.fams.iter().find(|f| f.name == "Arial").unwrap();
        assert!(a.sys && a.files.iter().all(|f| f.path.ends_with(".ttf") || f.path.to_ascii_lowercase().contains("arial")));
        assert!(s.fams.windows(2).all(|w| w[0].name.to_lowercase() <= w[1].name.to_lowercase()), "danh sách phải xếp theo tên");
    }

    #[test]
    fn duong_dan_tu_so_dang_ky() {
        assert_eq!(font_path("arial.ttf"), Some(sys_dir().join("arial.ttf")));
        assert!(font_path("vgaoem.fon").is_none());
        assert!(font_path("").is_none());
        assert_eq!(font_path(r"C:\Users\a\AppData\Local\Microsoft\Windows\Fonts\Inter.otf"), Some(PathBuf::from(r"C:\Users\a\AppData\Local\Microsoft\Windows\Fonts\Inter.otf")));
    }
}
