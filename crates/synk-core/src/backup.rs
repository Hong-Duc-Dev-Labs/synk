// 0.9 — Sao lưu nhanh trước khi rút (A3).
// Bản soi gương KHÔNG xoá: <nơi lưu>\<thư mục tương đối trên ổ>\… giữ cùng cây; chỉ chép file mới / đã sửa
// (khác dung lượng hoặc ngày sửa lệch > 2 s); file xoá trên ổ vẫn còn ở nơi lưu. Chép qua .synk-tmp rồi đổi tên, giữ ngày sửa gốc.
// Cài đặt trong chup.txt: bk_on, bk_src (ngăn bằng |), bk_dest ('' = %USERPROFILE%\S.ynk Sao lưu\<tên ổ>), bk_last (json).
// Nhật ký %LOCALAPPDATA%\S.ynk\backup.log. Tiến độ qua event `backup`.
use crate::settings::{set_setting, setting};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const MAX_SRC: usize = 3;
static CANCEL: AtomicBool = AtomicBool::new(false);
static RUNNING: AtomicBool = AtomicBool::new(false);

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
pub struct Last {
    pub at: u64,
    pub copied: usize,
    pub bytes: u64,
    pub same: usize,
    pub failed: usize,
    pub ms: u64,
    /// thư mục nguồn không thấy trên ổ (đổi tên / dời chỗ) → bản sao lưu thiếu
    #[serde(default)]
    pub missing: Vec<String>,
}

impl Last {
    /// Câu cảnh báo khi bản sao lưu chưa đủ; None = đủ.
    pub fn problem(&self) -> Option<String> {
        let mut v = vec![];
        if !self.missing.is_empty() {
            v.push(format!("không thấy {} trên ổ", self.missing.join(", ")));
        }
        if self.failed > 0 {
            v.push(format!("{} file không chép được", self.failed));
        }
        (!v.is_empty()).then(|| v.join(" · "))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BState {
    pub on: bool,
    pub sources: Vec<String>,
    pub dest: String,
    def_root: String,
    last: Option<Last>,
    status: &'static str,
    err: String,
}

#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
pub struct Prog {
    pub status: &'static str,
    pub done: usize,
    pub total: usize,
    pub bytes: u64,
    pub total_bytes: u64,
    pub cur: String,
    pub seen: usize,
}

/* ----------------------------- cài đặt ----------------------------- */
fn on() -> bool { setting("bk_on").map(|v| v != "0").unwrap_or(true) }
fn sources() -> Vec<String> {
    setting("bk_src").unwrap_or_default().split('|').map(clean_rel).filter(|s| !s.is_empty()).take(MAX_SRC).collect()
}
fn dest_raw() -> String { setting("bk_dest").unwrap_or_default() }
fn def_root() -> PathBuf {
    std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_else(|| PathBuf::from("C:\\")).join("S.ynk Sao lưu")
}
/// Có cần sao lưu trước khi tháo ổ này không: đang bật, đã chọn thư mục, và không phải một ổ USB khác hẳn
/// (ổ khác serial với ổ đã sao lưu và không có thư mục nào trong danh sách).
pub fn wanted(letter: char, serial: &str) -> bool {
    let srcs = sources();
    if !on() || srcs.is_empty() {
        return false;
    }
    let known = setting("bk_serial").unwrap_or_default();
    let any = srcs.iter().any(|s| PathBuf::from(format!("{letter}:\\")).join(s).is_dir());
    any || !other_drive(&known, serial)
}
fn other_drive(known: &str, serial: &str) -> bool {
    !known.trim().is_empty() && !serial.trim().is_empty() && !known.trim().eq_ignore_ascii_case(serial.trim())
}
fn remember_drive(letter: char) {
    if let Some(d) = crate::drives::info(letter).filter(|d| !d.serial.trim().is_empty()) {
        set_setting("bk_serial", d.serial.trim());
    }
}

fn last() -> Option<Last> { serde_json::from_str(&setting("bk_last")?).ok() }

/// "G:\\Projects\\a\\" / "\\Projects/a" → "Projects\\a" (tương đối theo ổ, không theo chữ cái)
pub fn clean_rel(s: &str) -> String {
    let s = s.trim().replace('/', "\\");
    let s = if s.as_bytes().get(1) == Some(&b':') { s[2..].to_string() } else { s };
    s.split('\\').filter(|p| !p.is_empty() && *p != "." && *p != "..").collect::<Vec<_>>().join("\\")
}

/// tên thư mục an toàn từ tên ổ ("T7 Shield" → "T7 Shield"; rỗng → "O G")
fn safe_name(label: &str, letter: char) -> String {
    let n: String = label.chars().filter(|c| !"<>:\"/\\|?*".contains(*c) && !c.is_control()).collect();
    let n = n.trim().trim_end_matches('.').to_string();
    if n.is_empty() { format!("O {letter}") } else { n }
}

pub fn dest_for(letter: char, label: &str) -> PathBuf {
    let d = dest_raw();
    if d.is_empty() {
        def_root().join(safe_name(label, letter))
    } else if setting("bk_dest_sub").as_deref() == Some("1") {
        PathBuf::from(d).join(safe_name(label, letter)) // nơi lưu chọn từ bản này: mỗi ổ một thư mục con
    } else {
        PathBuf::from(d)
    }
}

fn state(status: &'static str, err: String) -> BState {
    BState { on: on(), sources: sources(), dest: dest_raw(), def_root: def_root().display().to_string(), last: last(), status, err }
}
fn idle() -> BState { state(if RUNNING.load(Ordering::SeqCst) { "copying" } else { "idle" }, String::new()) }

fn log(line: &str) { crate::settings::perf("backup.log", line); }

/* ----------------------------- sao lưu ----------------------------- */
fn skip_dir(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    matches!(n.as_str(), "$recycle.bin" | "system volume information" | "node_modules" | "media cache" | "media cache files" | "peak files")
}

fn mtime(m: &fs::Metadata) -> SystemTime { m.modified().unwrap_or(UNIX_EPOCH) }
fn differs(a: SystemTime, b: SystemTime) -> bool {
    let d = if a > b { a.duration_since(b) } else { b.duration_since(a) };
    d.map(|d| d > Duration::from_secs(2)).unwrap_or(true)
}

pub struct Job {
    src: PathBuf,
    dst: PathBuf,
    size: u64,
    mt: SystemTime,
    /// bản đang có ở nơi lưu được dời vào đây trước khi thay (giữ 1 đời)
    old: Option<PathBuf>,
}

/// Trong nơi lưu: chỗ giữ bản trước của file vừa bị thay.
pub const OLD_DIR: &str = "_ban-cu";

/// đi cây nguồn, so với đích → danh sách cần chép + số file không đổi
pub fn plan(src_root: &Path, dst_root: &Path, mut on_seen: impl FnMut(usize, &str)) -> Result<(Vec<Job>, usize), String> {
    let mut jobs = Vec::new();
    let mut same = 0usize;
    let mut seen = 0usize;
    let mut stack = vec![PathBuf::new()];
    while let Some(rel) = stack.pop() {
        if CANCEL.load(Ordering::SeqCst) { return Err("đã huỷ".into()); }
        let Ok(rd) = fs::read_dir(src_root.join(&rel)) else { continue };
        for e in rd.flatten() {
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name();
            let r = rel.join(&name);
            if ft.is_dir() {
                if !skip_dir(&name.to_string_lossy()) { stack.push(r); }
                continue;
            }
            if !ft.is_file() { continue; }
            let n = name.to_string_lossy();
            if n.ends_with(".synk-tmp") { continue; }
            seen += 1;
            if seen % 200 == 0 { on_seen(seen, &rel.to_string_lossy()); }
            let Ok(m) = e.metadata() else { continue };
            let dst = dst_root.join(&r);
            let need = match fs::metadata(&dst) {
                Ok(dm) => dm.len() != m.len() || differs(mtime(&m), mtime(&dm)),
                Err(_) => true,
            };
            if need { jobs.push(Job { src: e.path(), dst, size: m.len(), mt: mtime(&m), old: None }); } else { same += 1; }
        }
    }
    on_seen(seen, "");
    Ok((jobs, same))
}

fn copy_one(j: &Job, buf: &mut [u8], mut on_bytes: impl FnMut(u64)) -> std::io::Result<()> {
    if let Some(p) = j.dst.parent() { fs::create_dir_all(p)?; }
    let mut tmp = j.dst.clone().into_os_string();
    tmp.push(".synk-tmp");
    let tmp = PathBuf::from(tmp);
    let res = (|| -> std::io::Result<()> {
        let mut r = fs::File::open(&j.src)?;
        let mut w = fs::File::create(&tmp)?;
        loop {
            if CANCEL.load(Ordering::SeqCst) { return Err(std::io::Error::new(std::io::ErrorKind::Interrupted, "đã huỷ")); }
            let n = r.read(buf)?;
            if n == 0 { break; }
            w.write_all(&buf[..n])?;
            on_bytes(n as u64);
        }
        w.flush()?;
        let _ = w.set_modified(j.mt);
        drop(w);
        // file đích chỉ-đọc → bỏ cờ để thay được
        if let Ok(m) = fs::metadata(&j.dst) {
            let mut p = m.permissions();
            if p.readonly() { #[allow(clippy::permissions_set_readonly_false)] p.set_readonly(false); let _ = fs::set_permissions(&j.dst, p); }
        }
        match j.old.as_ref().filter(|_| j.dst.exists()) {
            Some(old) => {
                if let Some(p) = old.parent() { fs::create_dir_all(p)?; }
                let _ = fs::remove_file(old);
                fs::rename(&j.dst, old)?;
                fs::rename(&tmp, &j.dst).inspect_err(|_| { let _ = fs::rename(old, &j.dst); })
            }
            None => fs::rename(&tmp, &j.dst),
        }
    })();
    if res.is_err() { let _ = fs::remove_file(&tmp); }
    res
}

/// chạy sao lưu (luồng gọi tự lo chạy nền). Lỗi từng file → đếm `failed`, chạy tiếp; lỗi chung / huỷ → Err.
pub fn run(letter: char, srcs: &[String], dest: &Path, mut emit: impl FnMut(&'static str, usize, usize, u64, u64, &str, usize)) -> Result<Last, String> {
    let t0 = Instant::now();
    if dest.to_string_lossy().to_ascii_uppercase().starts_with(&format!("{letter}:")) {
        return Err("Nơi lưu nằm trên chính ổ này — chọn ổ C, ổ khác hoặc NAS".into());
    }
    fs::create_dir_all(dest).map_err(|e| format!("Không tạo được nơi lưu {}: {e}", dest.display()))?;
    let mut jobs = Vec::new();
    let mut missing = Vec::new();
    let mut same = 0;
    let mut seen_base = 0;
    for s in srcs {
        let src_root = PathBuf::from(format!("{letter}:\\")).join(s);
        if !src_root.is_dir() { log(&format!("bỏ qua {} (không thấy trên ổ)", src_root.display())); missing.push(s.clone()); continue; }
        let (mut j, sm) = plan(&src_root, &dest.join(s), |n, cur| emit("scanning", 0, 0, 0, 0, &format!("{s}\\{cur}"), seen_base + n))?;
        let dst_root = dest.join(s);
        for x in &mut j {
            x.old = x.dst.strip_prefix(&dst_root).ok().map(|r| dest.join(OLD_DIR).join(s).join(r));
        }
        seen_base += j.len() + sm;
        same += sm;
        jobs.extend(j);
    }
    let total = jobs.len();
    let total_bytes: u64 = jobs.iter().map(|j| j.size).sum();
    let mut bytes = 0u64;
    let mut failed = 0usize;
    let mut copied = 0usize;
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    let mut tick = Instant::now();
    let root = PathBuf::from(format!("{letter}:\\"));
    for (i, j) in jobs.iter().enumerate() {
        let cur = j.src.strip_prefix(&root).unwrap_or(&j.src).to_string_lossy().into_owned();
        emit("copying", i, total, bytes, total_bytes, &cur, seen_base);
        let before = bytes;
        let r = copy_one(j, &mut buf, |n| {
            bytes += n;
            if tick.elapsed() > Duration::from_millis(150) { emit("copying", i, total, bytes, total_bytes, &cur, seen_base); tick = Instant::now(); }
        });
        match r {
            Ok(()) => copied += 1,
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => return Err("đã huỷ".into()),
            Err(e) => { failed += 1; bytes = before + j.size; log(&format!("lỗi {cur}: {e}")); }
        }
    }
    emit("done", total, total, bytes, total_bytes, "", seen_base);
    let ms = t0.elapsed().as_millis() as u64;
    let at = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
    Ok(Last { at, copied, bytes, same, failed, ms, missing })
}

/* ----------------------------- lệnh ----------------------------- */
fn letter_of(s: &str) -> Result<char, String> {
    s.chars().next().filter(|c| c.is_ascii_alphabetic()).map(|c| c.to_ascii_uppercase()).ok_or_else(|| "chưa có ổ".to_string())
}
fn owner() -> isize {
    crate::sink::owner()
}

pub fn bk_state() -> BState { idle() }

pub fn bk_set(on: bool, sources: Vec<String>, dest: String) -> BState {
    set_setting("bk_on", if on { "1" } else { "0" });
    let mut v: Vec<String> = Vec::new();
    for s in sources.iter().map(|s| clean_rel(s)).filter(|s| !s.is_empty()) { if !v.iter().any(|x| x.eq_ignore_ascii_case(&s)) { v.push(s); } }
    v.truncate(MAX_SRC);
    set_setting("bk_src", &v.join("|"));
    set_setting("bk_dest", dest.trim());
    idle()
}

pub fn bk_pick_src(letter: String) -> Result<BState, String> {
    let l = letter_of(&letter)?;
    let o = owner();
    let root = PathBuf::from(format!("{l}:\\"));
    let start = root.clone();
    let picked = std::thread::spawn(move || crate::caidat::pick_folder(o, &start, "Chọn thư mục trên ổ để sao lưu"))
        .join().map_err(|_| "lỗi hộp chọn thư mục".to_string())??;
    let Some(p) = picked else { return Ok(idle()) };
    let ps = p.to_string_lossy().to_string();
    if !ps.to_ascii_uppercase().starts_with(&format!("{l}:")) {
        return Err(format!("Chỉ chọn thư mục nằm trên ổ {l}: — thư mục này ở chỗ khác"));
    }
    let mut v = sources();
    if v.len() >= MAX_SRC { return Err(format!("Tối đa {MAX_SRC} thư mục")); }
    let rel = clean_rel(&ps);
    if rel.is_empty() { return Err("Chọn một thư mục trên ổ, không chọn cả ổ".into()); }
    if !v.iter().any(|x| x.eq_ignore_ascii_case(&rel)) { v.push(rel); }
    remember_drive(l);
    set_setting("bk_src", &v.join("|"));
    Ok(idle())
}

pub fn bk_pick_dest(letter: Option<String>) -> Result<BState, String> {
    let o = owner();
    let start = { let d = dest_raw(); if d.is_empty() { def_root() } else { PathBuf::from(d) } };
    let start = if start.exists() { start } else { std::env::var_os("USERPROFILE").map(PathBuf::from).unwrap_or_default() };
    let picked = std::thread::spawn(move || crate::caidat::pick_folder(o, &start, "Chọn nơi lưu bản sao lưu (ổ C, ổ khác hoặc NAS)"))
        .join().map_err(|_| "lỗi hộp chọn thư mục".to_string())??;
    let Some(p) = picked else { return Ok(idle()) };
    if let Some(l) = letter.as_deref().and_then(|s| letter_of(s).ok()) {
        if p.to_string_lossy().to_ascii_uppercase().starts_with(&format!("{l}:")) {
            return Err("Nơi lưu nằm trên chính ổ đang sao lưu — chọn ổ C, ổ khác hoặc NAS".into());
        }
    }
    let probe = p.join(".synk-thu-ghi");
    fs::write(&probe, b"ok").map_err(|_| "Không ghi được vào thư mục này (thiếu quyền) — chọn thư mục khác".to_string())?;
    let _ = fs::remove_file(probe);
    set_setting("bk_dest", &p.display().to_string());
    set_setting("bk_dest_sub", "1");
    Ok(idle())
}

pub fn bk_open(letter: Option<String>, label: Option<String>) -> Result<(), String> {
    let l = letter.as_deref().and_then(|s| letter_of(s).ok()).unwrap_or('X');
    let d = dest_for(l, label.as_deref().unwrap_or(""));
    fs::create_dir_all(&d).map_err(|e| format!("Không tạo được {}: {e}", d.display()))?;
    std::process::Command::new("explorer.exe").arg(&d).spawn().map_err(|e| e.to_string())?;
    Ok(())
}

pub fn bk_cancel() { CANCEL.store(true, Ordering::SeqCst); }

pub fn bk_run(letter: String, label: Option<String>) -> Result<Last, String> {
    let l = letter_of(&letter)?;
    let srcs = sources();
    if srcs.is_empty() { return Err("Chưa chọn thư mục để sao lưu".into()); }
    if RUNNING.swap(true, Ordering::SeqCst) { return Err("Đang sao lưu".into()); }
    CANCEL.store(false, Ordering::SeqCst);
    let dest = dest_for(l, label.as_deref().unwrap_or(""));
    let res = crate::util::now(move || {
        log(&format!("bắt đầu {l}: [{}] → {}", srcs.join(", "), dest.display()));
        let r = run(l, &srcs, &dest, |status, done, total, bytes, total_bytes, cur, seen| {
            crate::sink::emit(crate::sink::Event::Backup(Prog { status, done, total, bytes, total_bytes, cur: cur.to_string(), seen }));
        });
        match &r {
            Ok(x) => {
                log(&format!("xong: chép {} file, {} MB, {} không đổi, {} lỗi, {} ms", x.copied, x.bytes / 1_000_000, x.same, x.failed, x.ms));
                if let Some(p) = x.problem() { log(&format!("chưa đủ: {p}")); }
                if x.missing.len() < srcs.len() { remember_drive(l); }
                if let Ok(j) = serde_json::to_string(x) { set_setting("bk_last", &j); }
            }
            Err(e) => log(&format!("dừng: {e}")),
        }
        r
    })
    .map_err(|e| e.to_string());
    RUNNING.store(false, Ordering::SeqCst);
    res?.map_err(|e| if e.contains("huỷ") { "đã huỷ".to_string() } else { e })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duong_dan_tuong_doi() {
        assert_eq!(clean_rel("G:\\Projects\\vlog\\"), "Projects\\vlog");
        assert_eq!(clean_rel("/DỰ ÁN CLAUDE/./S.ynk"), "DỰ ÁN CLAUDE\\S.ynk");
        assert_eq!(clean_rel("E:\\..\\x"), "x");
        assert_eq!(safe_name("T7: Shield?", 'G'), "T7 Shield");
        assert_eq!(safe_name("", 'G'), "O G");
    }

    #[test]
    fn thieu_nguon_hoac_file_loi_thi_bao() {
        assert_eq!(Last::default().problem(), None);
        let l = Last { missing: vec!["Du an".into()], failed: 2, ..Default::default() };
        assert_eq!(l.problem().unwrap(), "không thấy Du an trên ổ · 2 file không chép được");
        // bản ghi cũ chưa có `missing` vẫn đọc được
        assert!(serde_json::from_str::<Last>(r#"{"at":1,"copied":0,"bytes":0,"same":0,"failed":0,"ms":0}"#).is_ok());
    }

    #[test]
    fn o_khac_han_moi_bo_qua() {
        assert!(other_drive("A1", "B2"));
        assert!(!other_drive("A1", " a1 "));
        assert!(!other_drive("", "B2"), "chưa biết ổ nào thì phải hỏi");
        assert!(!other_drive("A1", ""));
    }

    #[test]
    fn giu_ban_cu_khi_thay() {
        let base = std::env::temp_dir().join(format!("synk-bk-cu-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        fs::create_dir_all(base.join("luu")).unwrap();
        let (src, dst, old) = (base.join("a.txt"), base.join("luu\\a.txt"), base.join("luu\\_ban-cu\\a.txt"));
        let mut buf = vec![0u8; 1024];
        for text in ["mot", "hai", "ba"] {
            fs::write(&src, text).unwrap();
            let j = Job { src: src.clone(), dst: dst.clone(), size: 3, mt: SystemTime::now(), old: Some(old.clone()) };
            copy_one(&j, &mut buf, |_| {}).unwrap();
        }
        assert_eq!(fs::read_to_string(&dst).unwrap(), "ba");
        assert_eq!(fs::read_to_string(&old).unwrap(), "hai");
        let _ = fs::remove_dir_all(&base);
    }

    #[test]
    fn soi_guong_khong_xoa() {
        let base = std::env::temp_dir().join(format!("synk-bk-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let src = base.join("src");
        let dst = base.join("dst");
        fs::create_dir_all(src.join("a\\b")).unwrap();
        fs::create_dir_all(src.join("node_modules")).unwrap();
        fs::write(src.join("a\\one.txt"), b"1").unwrap();
        fs::write(src.join("a\\b\\two.bin"), vec![3u8; 6 * 1024 * 1024]).unwrap();
        fs::write(src.join("node_modules\\skip.js"), b"x").unwrap();
        let go = |n: &mut usize| {
            let (jobs, same) = plan(&src, &dst, |_, _| {}).unwrap();
            let mut buf = vec![0u8; 1024 * 1024];
            for j in &jobs { copy_one(j, &mut buf, |_| {}).unwrap(); }
            *n = jobs.len();
            same
        };
        let mut n = 0;
        assert_eq!(go(&mut n), 0);
        assert_eq!(n, 2);
        assert_eq!(fs::metadata(dst.join("a\\b\\two.bin")).unwrap().len(), 6 * 1024 * 1024);
        assert!(!dst.join("node_modules").exists());
        // ngày sửa giữ nguyên → lần 2 không chép gì
        assert_eq!(go(&mut n), 2);
        assert_eq!(n, 0);
        // sửa 1 file + xoá 1 file ở nguồn → chỉ chép file sửa, file xoá vẫn còn ở đích
        std::thread::sleep(Duration::from_millis(50));
        fs::write(src.join("a\\one.txt"), b"12").unwrap();
        fs::remove_file(src.join("a\\b\\two.bin")).unwrap();
        assert_eq!(go(&mut n), 0);
        assert_eq!(n, 1);
        assert_eq!(fs::read(dst.join("a\\one.txt")).unwrap(), b"12");
        assert!(dst.join("a\\b\\two.bin").exists());
        let _ = fs::remove_dir_all(&base);
    }
}
