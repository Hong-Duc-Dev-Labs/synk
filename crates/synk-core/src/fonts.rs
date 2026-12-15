//! 0.9 — Font đi theo ổ. Font trong `<ổ USB>:\<thư mục>` (mặc định `Fonts`, tính theo ổ chứ không theo chữ cái)
//! được nạp tạm cho cả máy: AddFontResourceW + báo WM_FONTCHANGE. Không cài vào Windows — rút ổ / khởi động lại là hết.
//! GDI giữ file font đang nạp → phải gỡ (RemoveFontResourceW) trước khi khoá volume, khi ổ biến mất và khi thoát S.ynk.
//! Cài đặt: khoá `fonts_on` (1/0) + `fonts_dir` trong chup.txt. Giao diện: lib/fonts.svelte.ts (event `fonts`).

use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::Graphics::Gdi::{AddFontResourceW, RemoveFontResourceW};
use windows::Win32::UI::WindowsAndMessaging::{SendMessageTimeoutW, HWND_BROADCAST, SMTO_ABORTIFHUNG, WM_FONTCHANGE};

use crate::settings::{set_setting, setting};
use crate::util::wide;

pub(crate) const EXTS: [&str; 4] = ["ttf", "otf", "ttc", "otc"];
const MAX_FILES: usize = 5000;

#[derive(Serialize, Clone)]
pub struct Fam {
    pub name: String,
    pub styles: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct State {
    /// off · nodrive · nodir · empty · loading · loaded · unloaded · error
    pub status: &'static str,
    pub count: usize,
    pub fams: Vec<Fam>,
    pub at: u64,
    pub err: String,
    pub skipped: usize,
    pub on: bool,
    pub dir: String,
}

struct Inner {
    st: State,
    /// đường dẫn (UTF-16, có \0) đã AddFontResourceW thành công — để gỡ đúng từng file
    loaded: Vec<Vec<u16>>,
    /// ổ đang gắn font (None = chưa có ổ USB)
    letter: Option<char>,
}

static ST: Mutex<Inner> = Mutex::new(Inner {
    st: State { status: "nodrive", count: 0, fams: Vec::new(), at: 0, err: String::new(), skipped: 0, on: true, dir: String::new() },
    loaded: Vec::new(),
    letter: None,
});

pub fn enabled() -> bool {
    setting("fonts_on").map_or(true, |v| v.trim() != "0")
}
pub fn dir_name() -> String {
    setting("fonts_dir").map(|s| clean_dir(&s)).filter(|s| !s.is_empty()).unwrap_or_else(|| "Fonts".into())
}
/// "G:\Design\Fonts\" → "Design\Fonts" (bỏ chữ ổ, gạch đầu/cuối, chặn "..")
fn clean_dir(s: &str) -> String {
    let s = s.trim().replace('/', "\\");
    let s = if s.len() >= 2 && s.as_bytes()[1] == b':' { &s[2..] } else { &s[..] };
    s.split('\\').filter(|p| !p.is_empty() && *p != "." && *p != "..").collect::<Vec<_>>().join("\\")
}
fn root(letter: char) -> PathBuf {
    PathBuf::from(format!("{letter}:\\")).join(dir_name())
}
fn now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0)
}

fn snapshot() -> State {
    let mut s = ST.lock().unwrap().st.clone();
    s.on = enabled();
    s.dir = dir_name();
    s
}
fn emit() {
    crate::sink::emit(crate::sink::Event::Fonts(snapshot()));
}
fn set_status(status: &'static str) {
    ST.lock().unwrap().st.status = status;
    emit();
}

/// báo mọi cửa sổ danh sách font đã đổi (luồng riêng: app treo không làm S.ynk chờ)
fn broadcast() {
    std::thread::spawn(|| unsafe {
        let _ = SendMessageTimeoutW(HWND_BROADCAST, WM_FONTCHANGE, WPARAM(0), LPARAM(0), SMTO_ABORTIFHUNG, 1500, None);
    });
}

/* ------------------------------ quét + đọc tên font ------------------------------ */

fn collect(dir: &Path, depth: u32, out: &mut Vec<PathBuf>) {
    if depth > 6 || out.len() >= MAX_FILES {
        return;
    }
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        let Ok(ft) = e.file_type() else { continue };
        if ft.is_dir() {
            collect(&p, depth + 1, out);
        } else if p.extension().and_then(|x| x.to_str()).is_some_and(|x| EXTS.contains(&x.to_ascii_lowercase().as_str())) {
            out.push(p);
            if out.len() >= MAX_FILES {
                return;
            }
        }
    }
}

fn be16(b: &[u8], o: usize) -> Option<u16> {
    b.get(o..o + 2).map(|x| u16::from_be_bytes([x[0], x[1]]))
}
fn be32(b: &[u8], o: usize) -> Option<u32> {
    b.get(o..o + 4).map(|x| u32::from_be_bytes([x[0], x[1], x[2], x[3]]))
}

/// (họ, kiểu) cho từng mặt chữ trong file (.ttc có nhiều mặt)
pub fn face_names(data: &[u8]) -> Vec<(String, String)> {
    let offs: Vec<usize> = if data.get(0..4) == Some(b"ttcf") {
        let n = be32(data, 8).unwrap_or(0).min(256) as usize;
        (0..n).filter_map(|i| be32(data, 12 + i * 4).map(|o| o as usize)).collect()
    } else {
        vec![0]
    };
    offs.into_iter().filter_map(|o| face(data, o)).collect()
}

fn face(d: &[u8], off: usize) -> Option<(String, String)> {
    let ver = be32(d, off)?;
    if ver != 0x0001_0000 && ver != 0x4F54_544F /* OTTO */ && ver != 0x7472_7565 /* true */ {
        return None;
    }
    let n = be16(d, off + 4)? as usize;
    let name = (0..n).find_map(|i| {
        let r = off + 12 + i * 16;
        (d.get(r..r + 4)? == b"name").then(|| be32(d, r + 8).map(|o| o as usize)).flatten()
    })?;
    names_in(d.get(name..)?)
}

/// Tên (họ, kiểu) trong một bảng `name` (bắt đầu ngay từ bảng, không phải đầu file).
fn names_in(t: &[u8]) -> Option<(String, String)> {
    let count = be16(t, 2)? as usize;
    let strs = be16(t, 4)? as usize;
    // chọn chuỗi tốt nhất cho mỗi nameID: Windows + tiếng Anh Mỹ > Windows khác ngôn ngữ > Mac Roman
    let mut best: [(u8, String); 18] = Default::default();
    for i in 0..count.min(2000) {
        let r = 6 + i * 12;
        let (pid, eid, lid, nid) = (be16(t, r)?, be16(t, r + 2)?, be16(t, r + 4)?, be16(t, r + 6)? as usize);
        if nid >= best.len() || ![1, 2, 16, 17].contains(&nid) {
            continue;
        }
        let (len, so) = (be16(t, r + 8)? as usize, be16(t, r + 10)? as usize);
        let Some(raw) = t.get(strs + so..strs + so + len) else { continue };
        let (score, txt) = match (pid, eid) {
            (3, 0 | 1 | 10) => {
                let u: Vec<u16> = raw.chunks_exact(2).map(|c| u16::from_be_bytes([c[0], c[1]])).collect();
                (if lid == 0x409 { 3 } else { 2 }, String::from_utf16_lossy(&u))
            }
            (1, 0) => (1, raw.iter().map(|&c| if c < 128 { c as char } else { '?' }).collect()),
            _ => continue,
        };
        let txt = txt.trim().to_string();
        if !txt.is_empty() && score > best[nid].0 {
            best[nid] = (score, txt);
        }
    }
    let fam = if !best[16].1.is_empty() { best[16].1.clone() } else { best[1].1.clone() };
    let sty = if !best[17].1.is_empty() { best[17].1.clone() } else { best[2].1.clone() };
    (!fam.is_empty()).then(|| (fam, if sty.is_empty() { "Regular".into() } else { sty }))
}

/// (họ, kiểu) cho từng mặt chữ trong file font — chỉ đọc đầu file + bảng `name` (không đọc cả file:
/// quét vài trăm font trong Windows\Fonts vẫn nhanh, kể cả font CJK hàng chục MB).
pub fn face_names_at(p: &std::path::Path) -> Vec<(String, String)> {
    use std::io::Read;
    let Ok(mut f) = std::fs::File::open(p) else { return Vec::new() };
    let mut head = [0u8; 12];
    if f.read_exact(&mut head).is_err() {
        return Vec::new();
    }
    let offs: Vec<u64> = if &head[0..4] == b"ttcf" {
        let n = u32::from_be_bytes([head[8], head[9], head[10], head[11]]).min(256) as usize;
        let mut b = vec![0u8; n * 4];
        if f.read_exact(&mut b).is_err() {
            return Vec::new();
        }
        b.chunks_exact(4).map(|c| u32::from_be_bytes([c[0], c[1], c[2], c[3]]) as u64).collect()
    } else {
        vec![0]
    };
    offs.into_iter().filter_map(|o| face_in_file(&mut f, o)).collect()
}

fn face_in_file(f: &mut std::fs::File, off: u64) -> Option<(String, String)> {
    use std::io::{Read, Seek, SeekFrom};
    f.seek(SeekFrom::Start(off)).ok()?;
    let mut h = [0u8; 12];
    f.read_exact(&mut h).ok()?;
    let ver = u32::from_be_bytes([h[0], h[1], h[2], h[3]]);
    if ver != 0x0001_0000 && ver != 0x4F54_544F && ver != 0x7472_7565 {
        return None;
    }
    let n = u16::from_be_bytes([h[4], h[5]]) as usize;
    if n == 0 || n > 512 {
        return None;
    }
    let mut dir = vec![0u8; n * 16];
    f.read_exact(&mut dir).ok()?;
    let rec = dir.chunks_exact(16).find(|r| &r[0..4] == b"name")?;
    let o = u32::from_be_bytes([rec[8], rec[9], rec[10], rec[11]]) as u64;
    let len = u32::from_be_bytes([rec[12], rec[13], rec[14], rec[15]]) as usize;
    if len == 0 || len > 4 << 20 {
        return None;
    }
    f.seek(SeekFrom::Start(o)).ok()?;
    let mut t = vec![0u8; len];
    f.read_exact(&mut t).ok()?;
    names_in(&t)
}

/* ------------------------------ nạp / gỡ ------------------------------ */

/// gỡ hết font đã nạp. Trả số file đã gỡ.
pub fn unload_all() -> usize {
    let list = std::mem::take(&mut ST.lock().unwrap().loaded);
    let n = list.len();
    for p in &list {
        unsafe {
            // nạp trùng nhiều lần thì gỡ đến khi hết
            for _ in 0..4 {
                if !RemoveFontResourceW(PCWSTR(p.as_ptr())).as_bool() {
                    break;
                }
            }
        }
    }
    if n > 0 {
        broadcast();
    }
    let mut g = ST.lock().unwrap();
    g.st.count = 0;
    g.st.fams.clear();
    n
}

fn load(letter: char) {
    unload_all();
    {
        let mut g = ST.lock().unwrap();
        g.letter = Some(letter);
        g.st.err.clear();
        g.st.skipped = 0;
    }
    if !enabled() {
        return set_status("off");
    }
    let dir = root(letter);
    if !dir.is_dir() {
        return set_status("nodir");
    }
    set_status("loading");
    let mut files = Vec::new();
    collect(&dir, 0, &mut files);
    if files.is_empty() {
        return set_status("empty");
    }
    let mut fams: std::collections::BTreeMap<String, Vec<String>> = Default::default();
    let (mut loaded, mut skipped) = (Vec::new(), 0usize);
    for f in &files {
        let names = std::fs::read(f).map(|d| face_names(&d)).unwrap_or_default();
        if names.is_empty() {
            skipped += 1;
            continue;
        }
        let w = wide(&f.display().to_string());
        if unsafe { AddFontResourceW(PCWSTR(w.as_ptr())) } <= 0 {
            skipped += 1;
            continue;
        }
        loaded.push(w);
        for (fam, sty) in names {
            let v = fams.entry(fam).or_default();
            if !v.contains(&sty) {
                v.push(sty);
            }
        }
    }
    broadcast();
    let count = loaded.len();
    let mut g = ST.lock().unwrap();
    // ổ bị rút / người dùng tắt trong lúc đang nạp → gỡ ngay phần vừa nạp
    if g.letter != Some(letter) || !enabled() {
        drop(g);
        for p in &loaded {
            unsafe {
                let _ = RemoveFontResourceW(PCWSTR(p.as_ptr()));
            }
        }
        broadcast();
        return;
    }
    g.loaded = loaded;
    g.st.count = count;
    g.st.fams = fams.into_iter().map(|(name, styles)| Fam { name, styles }).collect();
    g.st.at = now_ms();
    g.st.skipped = skipped;
    g.st.status = if count > 0 { "loaded" } else { "error" };
    if count == 0 {
        g.st.err = format!("{} file trong {} không nạp được (không phải font hoặc file hỏng)", files.len(), dir.display());
    }
    drop(g);
    emit();
}

fn spawn_load(letter: char) {
    std::thread::Builder::new().name("synk-fonts".into()).spawn(move || load(letter)).ok();
}

/// luồng số liệu gọi mỗi khi ổ USB đang theo dõi đổi (cắm / rút / đổi ổ)
pub fn on_target(target: Option<char>) {
    let prev = ST.lock().unwrap().letter;
    if prev == target {
        return;
    }
    match target {
        Some(l) => spawn_load(l),
        None => {
            // ổ đã biến mất (rút đột ngột / tháo xong): gỡ theo danh sách — GDI gỡ theo đường dẫn, không cần file còn đó
            unload_all();
            let mut g = ST.lock().unwrap();
            g.letter = None;
            g.st.status = if enabled() { "nodrive" } else { "off" };
            drop(g);
            emit();
        }
    }
}

/// trước khi khoá volume khi tháo: gỡ font của ổ đó. Trả số file đã gỡ.
pub fn unload_for_eject(letter: char) -> usize {
    if ST.lock().unwrap().letter != Some(letter) {
        return 0;
    }
    let n = unload_all();
    set_status("unloaded");
    n
}
/// tháo thất bại → nạp lại
pub fn reload_after_fail(letter: char) {
    if enabled() && ST.lock().unwrap().letter == Some(letter) {
        spawn_load(letter);
    }
}
/// (trạng thái, số font) — rẻ, cho chip trên thẻ ổ (không chép danh sách họ font)
pub fn brief() -> (&'static str, usize) {
    let g = ST.lock().unwrap();
    (g.st.status, g.st.count)
}
pub fn count() -> usize {
    ST.lock().unwrap().st.count
}

/* ------------------------------ lệnh cho giao diện ------------------------------ */

pub fn fn_state() -> State {
    snapshot()
}

pub fn fn_load(letter: String, dir: String) -> State {
    let Some(l) = letter.chars().next().filter(|c| c.is_ascii_alphabetic()) else { return snapshot() };
    let d = clean_dir(&dir);
    if !d.is_empty() && d != dir_name() {
        set_setting("fonts_dir", &d);
    }
    load(l.to_ascii_uppercase());
    snapshot()
}

pub fn fn_unload() -> State {
    unload_all();
    set_status("unloaded");
    snapshot()
}

/// bật/tắt + đổi thư mục: tắt → gỡ; bật / đổi thư mục → nạp lại từ ổ hiện tại
pub fn fn_set(on: bool, dir: String) -> State {
    set_setting("fonts_on", if on { "1" } else { "0" });
    let d = clean_dir(&dir);
    set_setting("fonts_dir", if d.is_empty() { "Fonts" } else { &d });
    let letter = ST.lock().unwrap().letter;
    match (on, letter) {
        (false, _) => {
            unload_all();
            set_status("off");
        }
        (true, Some(l)) => load(l),
        (true, None) => set_status("nodrive"),
    }
    snapshot()
}

/// mở thư mục font (chưa có thì tạo)
pub fn fn_open(letter: String, dir: String) -> Result<(), String> {
    let l = letter.chars().next().filter(|c| c.is_ascii_alphabetic()).ok_or("chưa có ổ")?;
    let d = clean_dir(&dir);
    let p = PathBuf::from(format!("{l}:\\")).join(if d.is_empty() { "Fonts".into() } else { d });
    std::fs::create_dir_all(&p).map_err(|e| format!("Không tạo được {}: {e}", p.display()))?;
    std::process::Command::new("explorer.exe").arg(&p).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_dir_bo_chu_o() {
        assert_eq!(clean_dir("G:\\Design\\Fonts\\"), "Design\\Fonts");
        assert_eq!(clean_dir("/Fonts/"), "Fonts");
        assert_eq!(clean_dir("..\\..\\Windows"), "Windows");
        assert_eq!(clean_dir(""), "");
    }

    #[test]
    fn doc_ten_font_he_thong() {
        // font có sẵn trên mọi Windows: Arial (TTF), Cambria (TTC: Cambria + Cambria Math)
        let win = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
        let arial = std::fs::read(format!("{win}\\Fonts\\arial.ttf")).unwrap();
        assert_eq!(face_names(&arial), vec![("Arial".to_string(), "Regular".to_string())]);
        if let Ok(c) = std::fs::read(format!("{win}\\Fonts\\cambria.ttc")) {
            let n = face_names(&c);
            assert!(n.iter().any(|(f, _)| f == "Cambria Math"), "{n:?}");
        }
        assert!(face_names(b"khong phai font").is_empty());
    }

    #[test]
    fn nap_go_font_that() {
        // chép tạm 1 font ra %TEMP% → AddFontResourceW phải nạp được, RemoveFontResourceW gỡ được (không đụng font hệ thống)
        let win = std::env::var("WINDIR").unwrap_or("C:\\Windows".into());
        let dir = std::env::temp_dir().join("synk-font-test");
        let _ = std::fs::create_dir_all(&dir);
        let f = dir.join("synk_test.ttf");
        std::fs::copy(format!("{win}\\Fonts\\georgia.ttf"), &f).unwrap();
        let w = wide(&f.display().to_string());
        let n = unsafe { AddFontResourceW(PCWSTR(w.as_ptr())) };
        assert!(n >= 1, "AddFontResourceW = {n}");
        assert!(unsafe { RemoveFontResourceW(PCWSTR(w.as_ptr())) }.as_bool());
        assert!(std::fs::remove_file(&f).is_ok(), "gỡ xong phải xoá được file (GDI đã nhả)");
    }
}
