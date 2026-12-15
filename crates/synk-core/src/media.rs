// 0.9 — Kiểm tra media trước khi về (Premiere Pro).
// mc_scan: tìm .prproj sửa trong N ngày trên ổ USB (bỏ thư mục cache / auto-save), giải gzip, đọc các đường dẫn media
//          (<ActualMediaFilePath> / <FilePath>), file KHÔNG nằm trên ổ → 'out' (còn trên máy này) hoặc 'missing'.
// mc_collect: chép file đã chọn vào <thư mục dự án>\_media-ngoai\ (bản gốc giữ nguyên, KHÔNG sửa .prproj),
//          tiến độ qua event `media-prog` {done, bytes, cur}.
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const OUT_DIR: &str = "_media-ngoai";
const MAX_DEPTH: usize = 10;
const MAX_ENTRIES: usize = 400_000;
const MAX_PROJECTS: usize = 200;
const MAX_PRPROJ_BYTES: u64 = 512 * 1024 * 1024;

#[derive(Serialize, Clone, Debug)]
pub struct MFile {
    pub path: String,
    pub size: u64,
    pub state: &'static str, // out | missing | copied
    pub pick: bool,
}

#[derive(Serialize, Clone, Debug)]
pub struct Proj {
    pub name: String,
    pub path: String,
    pub modified: u64, // ms
    pub total: usize,
    pub files: Vec<MFile>,
}

#[derive(Serialize)]
pub struct ScanResult {
    pub projects: Vec<Proj>,
    pub scanned: usize,
}

/* ----------------------------- tìm .prproj ----------------------------- */
fn skip_dir(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n.starts_with('$')
        || n.starts_with('.')
        || matches!(
            n.as_str(),
            "system volume information"
                | "recycler"
                | "node_modules"
                | "media cache"
                | "media cache files"
                | "peak files"
                | "adobe premiere pro auto-save"
                | "adobe premiere pro preview files"
                | "adobe premiere pro video previews"
                | "adobe premiere pro audio previews"
                | "auto-save"
                | "cachefiles"
                | "proxies"
                | "target"
        )
        || n == OUT_DIR
}

fn find_projects(root: &Path, since: SystemTime) -> Vec<(PathBuf, SystemTime)> {
    let mut out = Vec::new();
    let mut stack = vec![(root.to_path_buf(), 0usize)];
    let mut seen = 0usize;
    while let Some((dir, depth)) = stack.pop() {
        let Ok(rd) = fs::read_dir(&dir) else { continue };
        for e in rd.flatten() {
            seen += 1;
            if seen > MAX_ENTRIES || out.len() >= MAX_PROJECTS { return out; }
            let Ok(ft) = e.file_type() else { continue };
            let name = e.file_name().to_string_lossy().into_owned();
            if ft.is_dir() {
                if depth < MAX_DEPTH && !skip_dir(&name) { stack.push((e.path(), depth + 1)); }
            } else if ft.is_file() && name.to_ascii_lowercase().ends_with(".prproj") {
                let Ok(md) = e.metadata() else { continue };
                let Ok(m) = md.modified() else { continue };
                if m >= since && md.len() <= MAX_PRPROJ_BYTES { out.push((e.path(), m)); }
            }
        }
    }
    out
}

/* ----------------------------- đọc .prproj ----------------------------- */
/// .prproj = XML nén gzip (bản rất cũ / xuất tay có thể là XML thường)
pub fn read_project(p: &Path) -> std::io::Result<String> {
    let raw = fs::read(p)?;
    if raw.starts_with(&[0x1f, 0x8b]) {
        let mut s = String::new();
        let mut d = flate2::read::MultiGzDecoder::new(&raw[..]);
        let mut buf = Vec::new();
        d.read_to_end(&mut buf)?;
        s.push_str(&String::from_utf8_lossy(&buf));
        Ok(s)
    } else {
        Ok(String::from_utf8_lossy(&raw).into_owned())
    }
}

fn unescape(s: &str) -> String {
    if !s.contains('&') { return s.to_string(); }
    let mut o = String::with_capacity(s.len());
    let mut rest = s;
    while let Some(i) = rest.find('&') {
        o.push_str(&rest[..i]);
        let tail = &rest[i..];
        let Some(j) = tail.find(';').filter(|&j| j <= 10) else { o.push('&'); rest = &tail[1..]; continue };
        let ent = &tail[1..j];
        let ch = match ent {
            "amp" => Some('&'), "lt" => Some('<'), "gt" => Some('>'), "quot" => Some('"'), "apos" => Some('\''),
            _ if ent.starts_with("#x") => u32::from_str_radix(&ent[2..], 16).ok().and_then(char::from_u32),
            _ if ent.starts_with('#') => ent[1..].parse().ok().and_then(char::from_u32),
            _ => None,
        };
        match ch { Some(c) => o.push(c), None => o.push_str(&tail[..=j]) }
        rest = &tail[j + 1..];
    }
    o.push_str(rest);
    o
}

/// mọi đường dẫn Windows tuyệt đối (X:\… hoặc \\máy\…) trong các thẻ đường dẫn media, không trùng (không phân biệt hoa thường)
pub fn media_paths(xml: &str) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for tag in ["ActualMediaFilePath", "FilePath"] {
        let open = format!("<{tag}>");
        let close = format!("</{tag}>");
        let mut rest = xml;
        while let Some(i) = rest.find(&open) {
            let after = &rest[i + open.len()..];
            let Some(j) = after.find(&close) else { break };
            let v = unescape(after[..j].trim());
            rest = &after[j + close.len()..];
            let b = v.as_bytes();
            let abs = (b.len() > 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\') || v.starts_with("\\\\");
            if !abs || ignored(&v) { continue; }
            if seen.insert(v.to_lowercase()) { out.push(v); }
        }
    }
    out
}

/// file của chính Adobe / Windows (LUT, hiệu ứng có sẵn…) — máy nào cũng có, không cần gom
fn ignored(p: &str) -> bool {
    let l = p.to_lowercase();
    let l = l.get(3..).unwrap_or("");
    l.starts_with("program files") || l.starts_with("programdata") || l.starts_with("windows\\")
        || [".prproj", ".cfa", ".pek", ".ims", ".mcdb", ".prmdc"].iter().any(|e| l.ends_with(e))
        || l.contains("\\media cache") || l.contains("\\peak files")
}

fn on_drive(p: &str, letter: char) -> bool {
    p.as_bytes().first().map(|c| c.to_ascii_uppercase() as char) == Some(letter) && p.as_bytes().get(1) == Some(&b':')
}

fn ms(t: SystemTime) -> u64 { t.duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0) }

pub fn check_project(path: &Path, modified: SystemTime, letter: char) -> Option<Proj> {
    let xml = read_project(path).ok()?;
    let paths = media_paths(&xml);
    let proj_dir = path.parent()?.to_path_buf();
    let mut files = Vec::new();
    for p in &paths {
        if on_drive(p, letter) { continue; }
        // dự án làm ở máy khác (ổ T7 mang chữ cái khác) → thử cùng đường dẫn trên ổ này
        if p.as_bytes().get(1) == Some(&b':') {
            let alt = format!("{letter}{}", &p[1..]);
            if Path::new(&alt).is_file() { continue; }
        }
        let fp = Path::new(p);
        match fs::metadata(fp) {
            Ok(md) if md.is_file() => {
                let size = md.len();
                let name = fp.file_name().map(|n| n.to_owned()).unwrap_or_default();
                let copied = fs::metadata(proj_dir.join(OUT_DIR).join(&name)).map(|m| m.len() == size).unwrap_or(false);
                files.push(MFile { path: p.clone(), size, state: if copied { "copied" } else { "out" }, pick: !copied });
            }
            Ok(_) => {} // thư mục (chuỗi ảnh…): bỏ qua
            Err(_) => files.push(MFile { path: p.clone(), size: 0, state: "missing", pick: false }),
        }
    }
    if !files.iter().any(|f| f.state != "copied") { return None; }
    files.sort_by_key(|f| match f.state { "out" => 0, "missing" => 1, _ => 2 });
    Some(Proj {
        name: path.file_name()?.to_string_lossy().into_owned(),
        path: path.to_string_lossy().into_owned(),
        modified: ms(modified),
        total: paths.len(),
        files,
    })
}

pub fn scan(letter: char, days: u64) -> ScanResult {
    let root = PathBuf::from(format!("{letter}:\\"));
    let since = SystemTime::now() - Duration::from_secs(days.max(1) * 86_400);
    let found = find_projects(&root, since);
    let scanned = found.len();
    let mut projects: Vec<Proj> = found.iter().filter_map(|(p, m)| check_project(p, *m, letter)).collect();
    projects.sort_by(|a, b| b.modified.cmp(&a.modified));
    ScanResult { projects, scanned }
}

/* ----------------------------- gom file ----------------------------- */
#[derive(Deserialize)]
pub struct Job {
    pub project: String,
    pub file: String,
}

#[derive(Serialize, Clone)]
pub struct Prog {
    pub done: usize,
    pub bytes: u64,
    pub cur: String,
}

/// đích không trùng: cùng tên + cùng cỡ → coi như đã có (None); khác cỡ → "tên (2).đuôi"
fn dest_for(dir: &Path, src: &Path, size: u64) -> Option<PathBuf> {
    let name = src.file_name()?;
    let first = dir.join(name);
    match fs::metadata(&first) {
        Err(_) => return Some(first),
        Ok(m) if m.len() == size => return None,
        _ => {}
    }
    let stem = src.file_stem()?.to_string_lossy().into_owned();
    let ext = src.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    for i in 2..1000 {
        let p = dir.join(format!("{stem} ({i}){ext}"));
        match fs::metadata(&p) {
            Err(_) => return Some(p),
            Ok(m) if m.len() == size => return None,
            _ => {}
        }
    }
    None
}

pub fn collect(jobs: &[Job], mut on_prog: impl FnMut(usize, u64, &str)) -> Result<usize, String> {
    let mut bytes = 0u64;
    let mut copied = 0usize;
    let mut buf = vec![0u8; 4 * 1024 * 1024];
    let mut last = Instant::now();
    for (i, j) in jobs.iter().enumerate() {
        let src = Path::new(&j.file);
        let name = src.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        on_prog(i, bytes, &name);
        let dir = Path::new(&j.project).parent().ok_or("đường dẫn dự án lạ")?.join(OUT_DIR);
        fs::create_dir_all(&dir).map_err(|e| format!("Không tạo được thư mục {}: {e}", dir.display()))?;
        let size = fs::metadata(src).map_err(|e| format!("{name}: {e}"))?.len();
        let Some(dst) = dest_for(&dir, src, size) else { bytes += size; continue };
        let tmp = dst.with_extension(format!("{}.synk-tmp", dst.extension().map(|e| e.to_string_lossy().into_owned()).unwrap_or_default()));
        let res = (|| -> std::io::Result<()> {
            let mut r = fs::File::open(src)?;
            let mut w = fs::File::create(&tmp)?;
            loop {
                let n = r.read(&mut buf)?;
                if n == 0 { break; }
                w.write_all(&buf[..n])?;
                bytes += n as u64;
                if last.elapsed() > Duration::from_millis(150) { on_prog(i, bytes, &name); last = Instant::now(); }
            }
            w.flush()?;
            w.sync_all()?;
            drop(w);
            fs::rename(&tmp, &dst)
        })();
        if let Err(e) = res {
            let _ = fs::remove_file(&tmp);
            return Err(format!("Chép {name} hỏng: {e}"));
        }
        copied += 1;
    }
    on_prog(jobs.len(), bytes, "");
    Ok(copied)
}

/* ----------------------------- lệnh ----------------------------- */
pub fn mc_scan(letter: String, days: u64) -> Result<ScanResult, String> {
    let l = letter.chars().next().filter(|c| c.is_ascii_alphabetic()).ok_or("chưa có ổ")?.to_ascii_uppercase();
    crate::util::now(move || scan(l, days)).map_err(|e| e.to_string())
}

/// soát lại nhanh các dự án đã biết (lúc trượt tháo — không đi lại cả ổ)
pub fn mc_recheck(letter: String, paths: Vec<String>) -> Result<Vec<Proj>, String> {
    let l = letter.chars().next().filter(|c| c.is_ascii_alphabetic()).ok_or("chưa có ổ")?.to_ascii_uppercase();
    crate::util::now(move || {
        paths.iter().filter_map(|p| {
            let pb = PathBuf::from(p);
            let m = fs::metadata(&pb).and_then(|m| m.modified()).ok()?;
            check_project(&pb, m, l)
        }).collect()
    }).map_err(|e| e.to_string())
}

pub fn mc_collect(jobs: Vec<Job>) -> Result<usize, String> {
    crate::util::now(move || {
        collect(&jobs, |done, bytes, cur| { crate::sink::emit(crate::sink::Event::MediaProg(Prog { done, bytes, cur: cur.to_string() })); })
    })
    .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn doc_duong_dan_media() {
        let xml = r#"<Media><ActualMediaFilePath>C:\Users\A\Downloads\drone &amp; city.mp4</ActualMediaFilePath>
            <FilePath>C:\Users\A\Downloads\drone &amp; city.mp4</FilePath><FilePath>G:\Footage\a.MP4</FilePath>
            <FilePath>C:\Program Files\Adobe\Lumetri\LUTs\x.cube</FilePath><FilePath>relative\b.mp4</FilePath>
            <ActualMediaFilePath>\\nas\share\c.wav</ActualMediaFilePath></Media>"#;
        let v = media_paths(xml);
        assert_eq!(v, vec![r"C:\Users\A\Downloads\drone & city.mp4", r"\\nas\share\c.wav", r"G:\Footage\a.MP4"]);
        assert!(on_drive(r"g:\Footage\a.MP4", 'G'));
    }

    #[test]
    fn quet_va_gom_that() {
        let base = std::env::temp_dir().join(format!("synk-mc-{}", std::process::id()));
        let _ = fs::remove_dir_all(&base);
        let proj_dir = base.join("ProjectOnDrive");
        let ext_dir = base.join("Outside");
        fs::create_dir_all(&proj_dir).unwrap();
        fs::create_dir_all(&ext_dir).unwrap();
        let clip = ext_dir.join("clip.mp4");
        fs::write(&clip, vec![7u8; 5 * 1024 * 1024 + 13]).unwrap();
        let xml = format!(
            "<P><ActualMediaFilePath>{}</ActualMediaFilePath><FilePath>Q:\\khong\\co.mp4</FilePath></P>",
            clip.display()
        );
        let prproj = proj_dir.join("test.prproj");
        let mut gz = flate2::write::GzEncoder::new(fs::File::create(&prproj).unwrap(), flate2::Compression::default());
        gz.write_all(xml.as_bytes()).unwrap();
        gz.finish().unwrap();
        // chữ ổ giả 'Q' → file ở temp (C:) là ngoài ổ; Q:\khong\co.mp4 nằm "trên ổ" nên bỏ qua
        let p = check_project(&prproj, SystemTime::now(), 'Q').expect("có file ngoài ổ");
        assert_eq!(p.total, 2);
        assert_eq!(p.files.len(), 1);
        assert_eq!(p.files[0].state, "out");
        let jobs = vec![Job { project: prproj.to_string_lossy().into(), file: clip.to_string_lossy().into() }];
        let mut calls = 0;
        assert_eq!(collect(&jobs, |_, _, _| calls += 1).unwrap(), 1);
        assert!(calls >= 2);
        let dst = proj_dir.join(OUT_DIR).join("clip.mp4");
        assert_eq!(fs::metadata(&dst).unwrap().len(), 5 * 1024 * 1024 + 13);
        // gom lại lần 2: đã có cùng cỡ → không chép, quét lại → đã gom → dự án không còn trong danh sách
        assert_eq!(collect(&jobs, |_, _, _| {}).unwrap(), 0);
        assert!(check_project(&prproj, SystemTime::now(), 'Q').is_none());
        let _ = fs::remove_dir_all(&base);
    }
}

#[cfg(test)]
mod thu_that {
    #[test]
    #[ignore]
    fn quet_o_that() {
        let l = std::env::var("MC_O").unwrap_or("E".into()).chars().next().unwrap();
        let t = std::time::Instant::now();
        let r = super::scan(l, 3650);
        println!("ổ {l}: {} .prproj, {} dự án có file ngoài, {:?}", r.scanned, r.projects.len(), t.elapsed());
        for p in r.projects.iter().take(5) {
            println!("  {} — {} file / {} tổng", p.path, p.files.len(), p.total);
            for f in p.files.iter().take(4) { println!("     [{}] {} ({} B)", f.state, f.path, f.size); }
        }
    }
}
